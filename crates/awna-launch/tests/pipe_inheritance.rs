//! Service commands keep their output when a supervised run starts beside them.
#![cfg(target_vendor = "apple")]

#[path = "../../awna-run/tests/pipe_window/mod.rs"]
mod pipe_window;

use awna_launch::{Launchctl, Manager, State};
use awna_run::{Kill, Launch, Ran, Stderr, Stdin, Stdout, Tick, run};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("awna-launch-pipes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let program = dir.join("control");
        fs::write(
            &program,
            "#!/bin/sh\nprintf 'gui/501/com.example.alpha = {\\n\\tstate = running\\n\\tpid = 37027\\n}\\n'\n",
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        Self(dir)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_command_keeps_its_output_when_a_run_starts_beside_it() {
    let fixture = Fixture::new();
    let manager = Launchctl::new(fixture.0.join("control"), 501);
    let (opened_tx, opened_rx) = mpsc::channel();
    let (close_tx, close_rx) = mpsc::channel();
    let (answer_tx, answer_rx) = mpsc::channel();
    let victim = thread::spawn(move || {
        pipe_window::arm(opened_tx, close_rx);
        let _ = answer_tx.send(manager.state("com.example.alpha"));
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
        assert_eq!(
            answer.expect("the command did not answer while the neighbour was running"),
            Ok(State::Running { pid: Some(37027) })
        );
    });
}
