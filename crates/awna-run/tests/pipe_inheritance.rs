//! Runs keep their captured output when another run starts while a pipe is being opened.
//! Both ordinary capture and stderr sharing must close their pipes when the child exits.
#![cfg(target_vendor = "apple")]

use awna_run::{Kill, Launch, Ran, Stderr, Stdin, Stdout, Tick, run};
use std::{
    cell::RefCell,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::Duration,
};

// Take turns so another test's pipe window cannot block this test's neighbour
// through the process-wide start lock.
static TEST_LOCK: Mutex<()> = Mutex::new(());

thread_local! {
    static WINDOW: RefCell<Option<(Sender<()>, Receiver<()>)>> = const { RefCell::new(None) };
}

// Replaces the C library's pipe for this whole test binary: the statically linked
// standard library resolves the symbol here first.
#[unsafe(no_mangle)]
extern "C" fn pipe(ends: *mut libc::c_int) -> libc::c_int {
    // SAFETY: RTLD_NEXT looks up the next definition of the NUL-terminated symbol.
    let symbol = unsafe { libc::dlsym(libc::RTLD_NEXT, c"pipe".as_ptr()) };
    if symbol.is_null() {
        std::process::abort();
    }
    // SAFETY: The resolved pipe symbol has this C ABI and signature.
    let real_pipe = unsafe {
        std::mem::transmute::<
            *mut libc::c_void,
            unsafe extern "C" fn(*mut libc::c_int) -> libc::c_int,
        >(symbol)
    };
    // SAFETY: The caller supplies the same two-int storage required by the real pipe.
    let result = unsafe { real_pipe(ends) };
    if result == 0
        && let Some((opened, close)) = WINDOW.with(|window| window.borrow_mut().take())
    {
        let _ = opened.send(());
        let _ = close.recv_timeout(Duration::from_secs(10));
    }
    result
}

fn keeps_output(launch: Launch, stderr: Stderr, expected: &[u8]) {
    let _guard = TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let (opened_tx, opened_rx) = mpsc::channel();
    let (close_tx, close_rx) = mpsc::channel();
    let victim = thread::spawn(move || {
        WINDOW.with(|window| *window.borrow_mut() = Some((opened_tx, close_rx)));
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
        WINDOW.with(|window| *window.borrow_mut() = Some((opened_tx, close_rx)));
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
