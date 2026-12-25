//! Keychain commands and supervised runs must not inherit each other's pipes.
#![cfg(target_vendor = "apple")]

#[path = "../../awna-run/tests/older_copy/mod.rs"]
mod older_copy;
#[path = "../../awna-run/tests/pipe_window/mod.rs"]
mod pipe_window;

use awna_keystore::{CredentialStore, Item, Secret, SecurityCli};
use awna_run::{Kill, Launch, Ran, Stderr, Stdin, Stdout, run};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

static TEST_LOCK: Mutex<()> = Mutex::new(());

struct Fixture {
    dir: PathBuf,
    store: SecurityCli,
}

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "awna-keystore-pipes-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let program = dir.join("security");
        fs::write(
            &program,
            r#"#!/bin/sh
: > "$HOME/started"
remaining=150
while [ -f "$HOME/hold" ] && [ "$remaining" -gt 0 ]; do
    /bin/sleep 0.1
    remaining=$((remaining - 1))
done
case "$1" in
    -i) /bin/cat > /dev/null ;;
    find-generic-password) printf 'invented-token\n' ;;
    delete-generic-password) exit 0 ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let store = SecurityCli::with_program(program, Some(dir.clone().into_os_string()));
        Self { dir, store }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn item() -> Item {
    Item::new("awna-keystore.test", "invented", "Invented label").unwrap()
}

fn beside_an_older_copy<T: Send + 'static>(operation: impl FnOnce() -> T + Send + 'static) -> T {
    let (opened_tx, opened_rx) = mpsc::channel();
    let (close_tx, close_rx) = mpsc::channel();
    let (answer_tx, answer_rx) = mpsc::channel();
    let victim = thread::spawn(move || {
        pipe_window::arm(opened_tx, close_rx);
        let _ = answer_tx.send(operation());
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
    answer.expect("the secret operation did not answer while the neighbour was running")
}

#[test]
fn a_find_keeps_its_secret_to_itself() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let fixture = Fixture::new();
    let answer = beside_an_older_copy(move || {
        fixture
            .store
            .find(&item())
            .map(|value| value.map(|value| value.expose().to_owned()))
    });
    assert_eq!(answer, Ok(Some("invented-token".into())));
}

#[test]
fn a_store_keeps_its_secret_to_itself() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let fixture = Fixture::new();
    let answer = beside_an_older_copy(move || {
        fixture
            .store
            .store(&item(), &Secret::new("invented-token".into()))
    });
    assert_eq!(answer, Ok(()));
}

fn takes_no_pipe(delete: bool) {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let fixture = Fixture::new();
    fs::write(fixture.dir.join("hold"), "").unwrap();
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
    let store = fixture.store.clone();
    let neighbour = thread::spawn(move || {
        if delete {
            store.delete(&item())
        } else {
            store.exists(&item()).map(|_| ())
        }
    });
    let wait_for_started = |timeout| {
        let start = Instant::now();
        while !fixture.dir.join("started").exists() && start.elapsed() < timeout {
            thread::sleep(Duration::from_millis(10));
        }
        fixture.dir.join("started").exists()
    };
    let started = wait_for_started(Duration::from_millis(500));
    let _ = close_tx.send(());
    let started = started || wait_for_started(Duration::from_secs(5));
    let answer = answer_rx.recv_timeout(Duration::from_secs(5));
    let still_waiting = !neighbour.is_finished();
    let released = fs::remove_file(fixture.dir.join("hold"));
    let victim = victim.join();
    let neighbour = neighbour.join();

    assert!(opened, "the pipe window was not opened");
    assert!(started, "the stand-in did not start");
    assert!(still_waiting, "the stand-in ended before the answer check");
    released.unwrap();
    victim.unwrap();
    assert_eq!(neighbour.unwrap(), Ok(()));
    match answer.expect("the run did not answer while the stand-in was waiting") {
        Ran::Finished { status, stdout, .. } => {
            assert!(status.success(), "victim status: {status}");
            assert_eq!(stdout, b"hi\n");
        }
        other => panic!("the run must finish while the stand-in waits, got {other:?}"),
    }
}

#[test]
fn a_check_takes_no_pipe_from_a_run() {
    takes_no_pipe(false);
}

#[test]
fn a_delete_takes_no_pipe_from_a_run() {
    takes_no_pipe(true);
}
