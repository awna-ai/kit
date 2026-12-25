//! Runs keep their captured output when another run starts while a pipe is being opened.
//! Both ordinary capture and stderr sharing must close their pipes when the child exits.
#![cfg(target_vendor = "apple")]

mod pipe_window;
// A second copy of the lock's source, as an app gets when it pins two packages at two tags.
#[path = "../src/start_lock.rs"]
mod second_copy;

use awna_run::{Kill, Launch, Ran, Stderr, Stdin, Stdout, Tick, run};
use std::{
    io::{Read, Write},
    os::fd::AsRawFd,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

// Take turns so another test's pipe window cannot block this test's neighbour
// through the process-wide start lock.
static TEST_LOCK: Mutex<()> = Mutex::new(());

fn keeps_output(launch: Launch, stderr: Stderr, expected: &[u8]) {
    let _guard = TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let (opened_tx, opened_rx) = mpsc::channel();
    let (close_tx, close_rx) = mpsc::channel();
    let victim = thread::spawn(move || {
        pipe_window::arm(opened_tx, close_rx);
        run(
            &launch,
            Stdin::Null,
            Stdout::Capture { cap: 1024 },
            stderr,
            Kill::after(Duration::from_secs(30)),
            None,
            None,
        )
    });
    opened_rx.recv_timeout(Duration::from_secs(10)).expect(
        "the pipe override never reported opened; the inheritance window was not exercised",
    );

    let stop = AtomicBool::new(false);
    let (started_tx, started_rx) = mpsc::channel();
    thread::scope(|scope| {
        let neighbour = scope.spawn(|| {
            let mut report_started = |_| {
                let _ = started_tx.send(());
            };
            run(
                &Launch::new("/bin/sleep").arg("30"),
                Stdin::Null,
                Stdout::Null,
                Stderr::Null,
                Kill::after(Duration::from_secs(30)),
                Some(&stop),
                Some(Tick {
                    every: Duration::from_secs(30),
                    call: &mut report_started,
                }),
            )
        });
        let started = started_rx.recv_timeout(Duration::from_millis(500)).is_ok();
        let _ = close_tx.send(());
        let victim = victim.join();
        let started = started || started_rx.recv_timeout(Duration::from_secs(10)).is_ok();
        stop.store(true, Ordering::Relaxed);
        let neighbour = neighbour.join();

        match victim.expect("victim thread panicked") {
            Ran::Finished { status, stdout, .. } => {
                assert!(status.success(), "victim status: {status}");
                assert_eq!(stdout, expected);
            }
            other => panic!("victim must finish with its captured output, got {other:?}"),
        }
        let neighbour = neighbour.expect("neighbour thread panicked");
        assert!(matches!(neighbour, Ran::Stopped), "{neighbour:?}");
        assert!(
            started,
            "the neighbour never reported that its child started"
        );
    });
}

#[test]
fn a_stop_during_the_wait_to_start_starts_nothing() {
    let _guard = TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let (opened_tx, opened_rx) = mpsc::channel();
    let (close_tx, close_rx) = mpsc::channel();
    let first = thread::spawn(move || {
        pipe_window::arm(opened_tx, close_rx);
        run(
            &Launch::new("/bin/echo").arg("hi"),
            Stdin::Null,
            Stdout::Capture { cap: 1024 },
            Stderr::Null,
            Kill::after(Duration::from_secs(30)),
            None,
            None,
        )
    });
    opened_rx.recv_timeout(Duration::from_secs(10)).expect(
        "the pipe override never reported opened; the inheritance window was not exercised",
    );

    let stop = AtomicBool::new(false);
    let (started_tx, started_rx) = mpsc::channel();
    thread::scope(|scope| {
        let second = scope.spawn(|| {
            let mut report_started = |pid| {
                let _ = started_tx.send(pid);
            };
            run(
                &Launch::new("/bin/sleep").arg("30"),
                Stdin::Null,
                Stdout::Null,
                Stderr::Null,
                Kill::after(Duration::from_secs(30)),
                Some(&stop),
                Some(Tick {
                    every: Duration::from_secs(30),
                    call: &mut report_started,
                }),
            )
        });
        thread::sleep(Duration::from_millis(500));
        stop.store(true, Ordering::Relaxed);
        let _ = close_tx.send(());
        let first = first.join();
        let second = second.join();

        match first.expect("first thread panicked") {
            Ran::Finished { status, stdout, .. } => {
                assert!(status.success(), "first status: {status}");
                assert_eq!(stdout, b"hi\n");
            }
            other => panic!("first must finish with its captured output, got {other:?}"),
        }
        let second = second.expect("second thread panicked");
        assert!(matches!(second, Ran::Stopped), "{second:?}");
        assert!(
            started_rx.try_recv().is_err(),
            "the stopped run's tick was called"
        );
    });
}

#[test]
fn a_run_keeps_its_output_when_another_starts_beside_it() {
    keeps_output(Launch::new("/bin/echo").arg("hi"), Stderr::Null, b"hi\n");
}

#[test]
fn a_run_sharing_stderr_with_stdout_keeps_its_output_too() {
    keeps_output(
        Launch::new("/bin/sh").args(["-c", "echo out; echo err >&2"]),
        Stderr::SameAsStdout,
        b"out\nerr\n",
    );
}

#[test]
fn a_spawn_takes_no_pipe_from_a_run() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let (opened_tx, opened_rx) = mpsc::channel();
    let (close_tx, close_rx) = mpsc::channel();
    let (answer_tx, answer_rx) = mpsc::channel();
    let victim = thread::spawn(move || {
        pipe_window::arm(opened_tx, close_rx);
        let answer = run(
            &Launch::new("/bin/echo").arg("hi"),
            Stdin::Null,
            Stdout::Capture { cap: 1024 },
            Stderr::Null,
            Kill::after(Duration::from_secs(30)),
            None,
            None,
        );
        let _ = answer_tx.send(answer);
    });
    let opened = opened_rx.recv_timeout(Duration::from_secs(10)).is_ok();
    let (started_tx, started_rx) = mpsc::channel();
    let neighbour = thread::spawn(move || {
        let child = awna_run::spawn(std::process::Command::new("/bin/sleep").arg("30"));
        let _ = started_tx.send(());
        child
    });
    let started = started_rx.recv_timeout(Duration::from_millis(500)).is_ok();
    let _ = close_tx.send(());
    let started = started || started_rx.recv_timeout(Duration::from_secs(5)).is_ok();
    let answer = answer_rx.recv_timeout(Duration::from_secs(5));
    let cleanup = neighbour.join().map(|child| {
        child.map(|mut child| {
            let still_running = matches!(child.try_wait(), Ok(None));
            let _ = child.kill();
            (still_running, child.wait())
        })
    });
    let victim = victim.join();

    assert!(opened, "the pipe window was not opened");
    victim.unwrap();
    let (still_running, status) = cleanup.expect("neighbour thread panicked").unwrap();
    assert!(started, "the neighbour did not start");
    status.unwrap();
    assert!(still_running, "the neighbour ended before the answer check");
    match answer.expect("the run did not answer while the neighbour was running") {
        Ran::Finished { status, stdout, .. } => {
            assert!(status.success(), "victim status: {status}");
            assert_eq!(stdout, b"hi\n");
        }
        other => panic!("the run must finish while the neighbour runs, got {other:?}"),
    }
}

#[test]
fn a_run_takes_no_pipe_from_a_spawn() {
    let output = answer_beside_a_run(|| {
        awna_run::spawn(
            std::process::Command::new("/bin/echo")
                .arg("hi")
                .stdout(std::process::Stdio::piped()),
        )
        .and_then(|child| child.wait_with_output())
    })
    .unwrap();
    assert!(output.status.success(), "victim status: {}", output.status);
    assert_eq!(output.stdout, b"hi\n");
}

#[test]
fn a_run_takes_no_pipe_the_host_makes() {
    let bytes = answer_beside_a_run(|| {
        let (mut reader, mut writer) = awna_run::pipe()?;
        writer.write_all(b"hi\n")?;
        drop(writer);
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        std::io::Result::Ok(bytes)
    })
    .unwrap();
    assert_eq!(bytes, b"hi\n");
}

fn answer_beside_a_run<T: Send + 'static>(make: impl FnOnce() -> T + Send + 'static) -> T {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let (opened_tx, opened_rx) = mpsc::channel();
    let (close_tx, close_rx) = mpsc::channel();
    let (answer_tx, answer_rx) = mpsc::channel();
    let victim = thread::spawn(move || {
        pipe_window::arm(opened_tx, close_rx);
        let answer = make();
        let _ = answer_tx.send(answer);
    });
    let opened = opened_rx.recv_timeout(Duration::from_secs(10)).is_ok();
    let stop = AtomicBool::new(false);
    let (started_tx, started_rx) = mpsc::channel();
    thread::scope(|scope| {
        let neighbour = scope.spawn(|| {
            let mut report_started = |_| {
                let _ = started_tx.send(());
            };
            run(
                &Launch::new("/bin/sleep").arg("30"),
                Stdin::Null,
                Stdout::Null,
                Stderr::Null,
                Kill::after(Duration::from_secs(30)),
                Some(&stop),
                Some(Tick {
                    every: Duration::from_secs(30),
                    call: &mut report_started,
                }),
            )
        });
        let started = started_rx.recv_timeout(Duration::from_millis(500)).is_ok();
        let _ = close_tx.send(());
        let started = started || started_rx.recv_timeout(Duration::from_secs(5)).is_ok();
        let answer = answer_rx.recv_timeout(Duration::from_secs(5));
        let still_running = !neighbour.is_finished();
        stop.store(true, Ordering::Relaxed);
        let neighbour = neighbour.join();
        let victim = victim.join();

        assert!(opened, "the pipe window was not opened");
        assert!(started, "the neighbour did not start");
        assert!(still_running, "the neighbour ended before the answer check");
        assert!(matches!(neighbour.unwrap(), Ran::Stopped));
        victim.unwrap();
        answer.expect("the victim did not answer while the neighbour was running")
    })
}

#[test]
fn a_hosts_pipe_is_closed_in_a_child() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let (reader, writer) = awna_run::pipe().unwrap();
    for fd in [reader.as_raw_fd(), writer.as_raw_fd()] {
        // SAFETY: Both pipe ends remain open, and F_GETFD only reads descriptor flags.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
        assert!(
            flags >= 0,
            "F_GETFD failed: {}",
            std::io::Error::last_os_error()
        );
        assert_ne!(
            flags & libc::FD_CLOEXEC,
            0,
            "the pipe end is not close-on-exec"
        );
    }
}

#[test]
fn every_copy_of_the_crate_shares_one_lock() {
    spawn_waits_for_unlock(|| {
        let guard = second_copy::hold();
        move || drop(guard)
    });
}

#[test]
fn the_shared_lock_keeps_its_name() {
    // Released versions share the lock by this name alone.
    unsafe extern "C" {
        #[link_name = "awna_run_start_lock_v1"]
        static mut SHARED_START: libc::os_unfair_lock;
    }
    spawn_waits_for_unlock(|| {
        // SAFETY: The released symbol is an aligned, zero-initialized os_unfair_lock.
        unsafe { libc::os_unfair_lock_lock(&raw mut SHARED_START) };
        || {
            // SAFETY: This thread owns the lock and releases it exactly once.
            unsafe { libc::os_unfair_lock_unlock(&raw mut SHARED_START) };
        }
    });
}

fn spawn_waits_for_unlock<F: FnOnce()>(hold: impl FnOnce() -> F) {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let unlock = hold();
    let (ready_tx, ready_rx) = mpsc::channel();
    let (started_tx, started_rx) = mpsc::channel();
    let neighbour = thread::spawn(move || {
        let _ = ready_tx.send(());
        let child = awna_run::spawn(&mut std::process::Command::new("/usr/bin/true"));
        let _ = started_tx.send(child);
    });
    let ready = ready_rx.recv_timeout(Duration::from_secs(5)).is_ok();
    let early_child = started_rx.recv_timeout(Duration::from_millis(300));
    let blocked = matches!(early_child, Err(mpsc::RecvTimeoutError::Timeout));
    unlock();
    let child = early_child.or_else(|_| started_rx.recv_timeout(Duration::from_secs(5)));
    let status = child
        .map(|child| child.and_then(|mut child| child.wait()))
        .expect("the spawn stayed blocked after unlock");
    let neighbour = neighbour.join();

    neighbour.unwrap();
    assert!(ready, "the neighbour thread did not become ready");
    assert!(status.unwrap().success());
    assert!(blocked, "the held lock did not block the spawn");
}
