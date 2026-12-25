//! Service commands keep their output when a supervised run starts beside them.
#![cfg(target_vendor = "apple")]

#[path = "../../awna-run/tests/older_copy/mod.rs"]
mod older_copy;
#[path = "../../awna-run/tests/pipe_window/mod.rs"]
mod pipe_window;

use awna_launch::{Launchctl, Manager, State};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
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
    let (started_tx, started_rx) = mpsc::channel();
    let neighbour = thread::spawn(move || {
        let child = older_copy::spawn(
            Command::new("/bin/sleep")
                .arg("30")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
        );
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
    assert!(started, "the neighbour did not start");
    let (still_running, status) = cleanup.expect("neighbour thread panicked").unwrap();
    status.unwrap();
    assert!(still_running, "the neighbour ended before the answer check");
    victim.unwrap();
    assert_eq!(
        answer.expect("the command did not answer while the neighbour was running"),
        Ok(State::Running { pid: Some(37027) })
    );
}
