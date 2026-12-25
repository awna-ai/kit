// macOS has no pipe2: a child started between pipe creation and its close-on-exec
// mark can inherit the pipe. Serialize pipe creation with child starts.
// An app pinning packages at different tags links several copies of this crate.
// Apple's linker merges this weak symbol so those copies use one lock. The name
// and four-byte, zero-initialized layout are a contract between released versions:
// changing either requires a new name, leaving old copies with a separate lock.
#[cfg(target_vendor = "apple")]
std::arch::global_asm!(
    ".ifndef _awna_run_start_lock_v1",
    ".pushsection __DATA,__data",
    ".globl _awna_run_start_lock_v1",
    ".private_extern _awna_run_start_lock_v1",
    ".weak_definition _awna_run_start_lock_v1",
    ".p2align 2",
    "_awna_run_start_lock_v1:",
    ".long 0",
    ".popsection",
    ".endif",
);

// SAFETY: The assembly defines this symbol with the size, alignment and initial
// value of Apple's os_unfair_lock, and the linker merges its weak definitions.
#[cfg(target_vendor = "apple")]
unsafe extern "C" {
    #[link_name = "awna_run_start_lock_v1"]
    static mut START: libc::os_unfair_lock;
}

#[cfg(target_vendor = "apple")]
pub(super) struct Guard(std::marker::PhantomData<*mut ()>);

#[cfg(target_vendor = "apple")]
impl Drop for Guard {
    fn drop(&mut self) {
        // SAFETY: hold locked the merged, aligned word. The guard is not Send,
        // so only the owning thread can unlock it, exactly once on drop.
        unsafe { libc::os_unfair_lock_unlock(&raw mut START) };
    }
}

#[cfg(target_vendor = "apple")]
pub(super) fn hold() -> Guard {
    // SAFETY: START is a process-lifetime, four-byte aligned os_unfair_lock
    // initialized to zero. Every copy uses this same symbol and layout.
    unsafe { libc::os_unfair_lock_lock(&raw mut START) };
    Guard(std::marker::PhantomData)
}

#[cfg(not(target_vendor = "apple"))]
use std::sync::{Mutex, MutexGuard};

#[cfg(not(target_vendor = "apple"))]
static START: Mutex<()> = Mutex::new(());

#[cfg(not(target_vendor = "apple"))]
pub(super) fn hold() -> MutexGuard<'static, ()> {
    // The lock guards no data, so poisoning does not affect its use.
    START
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
