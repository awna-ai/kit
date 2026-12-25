use std::sync::{Mutex, MutexGuard};

// macOS has no pipe2: a child started between pipe creation and its close-on-exec
// mark can inherit the pipe. Serialize pipe creation with child starts.
static START: Mutex<()> = Mutex::new(());

pub(super) fn hold() -> MutexGuard<'static, ()> {
    // The lock guards no data, so poisoning does not affect its use.
    START
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
