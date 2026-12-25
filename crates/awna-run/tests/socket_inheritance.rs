//! A child must leave the host's descriptors behind, even during a socket's creation.
#![cfg(target_os = "macos")]

mod socket_window;

use awna_run::{Kill, Launch, Ran, Stderr, Stdin, Stdout, Tick, run, spawn};
use socket_window::Call;
use std::{
    fs::File,
    io::{self, Read},
    net::{TcpListener, TcpStream},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::process::CommandExt,
    },
    process::{Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

// Descriptor windows and the process-wide descriptor limit must take turns.
static TEST_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy)]
enum Start {
    Run,
    Spawn,
}

fn neighbour(start: Start, stop: &AtomicBool, started: mpsc::Sender<()>) -> io::Result<()> {
    match start {
        Start::Run => {
            let mut report_started = |_| {
                let _ = started.send(());
            };
            let answer = run(
                &Launch::new("/bin/sleep").arg("30"),
                Stdin::Null,
                Stdout::Null,
                Stderr::Null,
                Kill::after(Duration::from_secs(30)),
                Some(stop),
                Some(Tick {
                    every: Duration::from_secs(30),
                    call: &mut report_started,
                }),
            );
            match answer {
                Ran::Stopped => Ok(()),
                Ran::NotStarted(error) => Err(error),
                other => Err(io::Error::other(format!("neighbour ended: {other:?}"))),
            }
        }
        Start::Spawn => {
            let mut child = spawn(
                Command::new("/bin/sleep")
                    .arg("30")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null()),
            )?;
            let _ = started.send(());
            while !stop.load(Ordering::Relaxed) {
                match child.try_wait() {
                    Ok(None) => thread::sleep(Duration::from_millis(20)),
                    result => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(io::Error::other(format!("neighbour ended: {result:?}")));
                    }
                }
            }
            let killed = child.kill();
            let waited = child.wait();
            killed?;
            waited?;
            Ok(())
        }
    }
}

fn takes_no_connection(start: Start, call: Call) {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback listener");
    let address = listener.local_addr().unwrap();
    let peer = match call {
        Call::Socket => None,
        Call::Accept => Some(TcpStream::connect(address).expect("connect before accepting")),
    };
    let (opened_tx, opened_rx) = mpsc::channel();
    let (close_tx, close_rx) = mpsc::channel();
    let victim = thread::spawn(move || {
        socket_window::arm(call, opened_tx, close_rx);
        match call {
            Call::Socket => TcpStream::connect(address).map(drop),
            Call::Accept => listener.accept().map(drop),
        }
        .map(|()| listener)
    });
    let opened = opened_rx.recv_timeout(Duration::from_secs(10)).is_ok();
    let stop = AtomicBool::new(false);
    let (started_tx, started_rx) = mpsc::channel();
    thread::scope(|scope| {
        let neighbour = scope.spawn(|| neighbour(start, &stop, started_tx));
        // Keep the descriptor unmarked until the neighbour has actually started.
        let started = started_rx.recv_timeout(Duration::from_secs(5)).is_ok();
        let _ = close_tx.send(());
        let victim = victim.join();
        let eof = match &victim {
            Ok(Ok(listener)) => {
                let peer = match peer {
                    Some(peer) => Ok(peer),
                    None => listener.accept().map(|(peer, _)| peer),
                };
                peer.and_then(|mut peer| {
                    peer.set_read_timeout(Some(Duration::from_secs(5)))?;
                    peer.read(&mut [0])
                })
            }
            _ => Err(io::Error::other(
                "the victim did not finish opening its connection",
            )),
        };
        let still_running = !neighbour.is_finished();
        stop.store(true, Ordering::Relaxed);
        let neighbour = neighbour.join();

        assert!(opened, "the socket window was not opened");
        assert!(
            started,
            "the neighbour did not start while the socket window was open"
        );
        victim
            .expect("victim thread panicked")
            .expect("victim connection failed");
        neighbour
            .expect("neighbour thread panicked")
            .expect("neighbour cleanup failed");
        assert!(
            still_running,
            "the neighbour ended before the end-of-file check"
        );
        assert!(
            matches!(eof, Ok(0)),
            "the peer did not read end of file within 5 s: {eof:?}"
        );
    });
}

#[test]
fn a_run_takes_no_socket_the_host_opens() {
    takes_no_connection(Start::Run, Call::Socket);
}

#[test]
fn a_spawn_takes_no_socket_the_host_opens() {
    takes_no_connection(Start::Spawn, Call::Socket);
}

#[test]
fn a_run_takes_no_connection_the_host_accepts() {
    takes_no_connection(Start::Run, Call::Accept);
}

#[test]
fn a_spawn_takes_no_connection_the_host_accepts() {
    takes_no_connection(Start::Spawn, Call::Accept);
}

struct DescriptorLimit(libc::rlimit);

impl DescriptorLimit {
    fn raise() -> io::Result<Self> {
        // SAFETY: A zeroed rlimit is valid storage for getrlimit to initialize.
        let mut original: libc::rlimit = unsafe { std::mem::zeroed() };
        // SAFETY: original points to writable rlimit storage.
        if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut original) } != 0 {
            return Err(io::Error::last_os_error());
        }
        if original.rlim_cur < 10_400 {
            let raised = libc::rlimit {
                rlim_cur: 10_400,
                ..original
            };
            // SAFETY: raised is initialized and changes only this process's soft limit.
            if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raised) } != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(Self(original))
    }
}

impl Drop for DescriptorLimit {
    fn drop(&mut self) {
        // SAFETY: self.0 is the original limit read by getrlimit.
        assert_eq!(
            unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &self.0) },
            0,
            "restore descriptor limit: {}",
            io::Error::last_os_error()
        );
    }
}

#[test]
fn a_child_holds_only_its_stdio() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let limit = DescriptorLimit::raise().expect("raise soft descriptor limit to 10,400");
    let file = File::open("/dev/null").unwrap();
    let low = file.as_raw_fd();
    // SAFETY: file keeps low open; F_GETFD only reads its descriptor flags.
    let flags = unsafe { libc::fcntl(low, libc::F_GETFD) };
    assert!(
        flags >= 0,
        "read descriptor flags: {}",
        io::Error::last_os_error()
    );
    // SAFETY: file owns low; F_SETFD changes only its descriptor flags.
    assert_eq!(
        unsafe { libc::fcntl(low, libc::F_SETFD, flags & !libc::FD_CLOEXEC) },
        0
    );
    // SAFETY: low is open; F_DUPFD creates a new owned descriptor without close-on-exec.
    let high = unsafe { libc::fcntl(low, libc::F_DUPFD, 10_300) };
    assert!(
        high >= 10_300,
        "duplicate high descriptor: {}",
        io::Error::last_os_error()
    );
    // SAFETY: F_DUPFD returned a new descriptor that no other owner will close.
    let high = unsafe { OwnedFd::from_raw_fd(high) };
    for fd in [low, high.as_raw_fd()] {
        let arguments = [
            "-c".to_owned(),
            "[ -e /dev/fd/$1 ]".to_owned(),
            "descriptor-check".to_owned(),
            fd.to_string(),
        ];
        let plain = Command::new("/bin/sh").args(&arguments).status().unwrap();
        assert_eq!(plain.code(), Some(0), "the plain child must see fd {fd}");
        let ran = run(
            &Launch::new("/bin/sh").args(&arguments),
            Stdin::Null,
            Stdout::Null,
            Stderr::Null,
            Kill::after(Duration::from_secs(5)),
            None,
            None,
        );
        let ran = match ran {
            Ran::Finished { status, .. } => status,
            other => panic!("the descriptor check did not finish: {other:?}"),
        };
        let spawned = spawn(Command::new("/bin/sh").args(&arguments))
            .unwrap()
            .wait()
            .unwrap();
        assert_eq!(
            (ran.code(), spawned.code()),
            (Some(1), Some(1)),
            "run and spawn must leave host fd {fd} behind"
        );
    }
    drop(high);
    drop(file);
    drop(limit);
}

#[test]
fn a_reused_command_starts_again() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let mut command = Command::new("/bin/echo");
    command.arg("hi").stdout(Stdio::piped());
    for _ in 0..3 {
        let output = spawn(&mut command).unwrap().wait_with_output().unwrap();
        assert!(output.status.success(), "echo status: {}", output.status);
        assert_eq!(output.stdout, b"hi\n");
    }
}

#[test]
fn a_reused_command_drops_what_a_later_step_opens() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let file = File::open("/dev/null").unwrap();
    let source = file.as_raw_fd();
    // SAFETY: file owns source; F_DUPFD_CLOEXEC returns a new owned descriptor.
    let target = unsafe { libc::fcntl(source, libc::F_DUPFD_CLOEXEC, 200) };
    assert!(
        target >= 200,
        "reserve a descriptor: {}",
        io::Error::last_os_error()
    );
    // SAFETY: target was freshly returned by fcntl and has no other owner.
    drop(unsafe { OwnedFd::from_raw_fd(target) });

    let make_command = || {
        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            "[ -e /dev/fd/$1 ]",
            "descriptor-check",
            &target.to_string(),
        ]);
        command
    };
    let add_step = |command: &mut Command| {
        // SAFETY: This closure only duplicates and closes descriptors with system calls.
        // file remains open until both children have exited; target is free in the host.
        unsafe {
            command.pre_exec(move || {
                let duplicate = libc::dup(source);
                if duplicate == -1 {
                    return Err(io::Error::last_os_error());
                }
                if duplicate != target {
                    let copied = libc::dup2(duplicate, target);
                    let error = io::Error::last_os_error();
                    libc::close(duplicate);
                    if copied == -1 {
                        return Err(error);
                    }
                }
                Ok(())
            });
        }
    };
    let mut reused = make_command();
    assert_eq!(spawn(&mut reused).unwrap().wait().unwrap().code(), Some(1));
    add_step(&mut reused);
    let second = spawn(&mut reused).unwrap().wait().unwrap();
    let mut plain = make_command();
    add_step(&mut plain);
    assert_eq!(
        plain.status().unwrap().code(),
        Some(0),
        "the plain child must see the later descriptor"
    );
    assert_eq!(
        second.code(),
        Some(1),
        "the newest step must remove the later descriptor"
    );
}

#[test]
fn a_program_that_is_missing_is_still_an_error() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let missing = std::env::current_exe()
        .unwrap()
        .with_file_name("missing-program");
    assert!(!missing.exists(), "the missing program must not exist");
    let error = spawn(&mut Command::new(missing)).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
}
