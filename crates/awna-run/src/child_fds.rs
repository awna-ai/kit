use std::{
    io,
    mem::MaybeUninit,
    os::unix::process::CommandExt,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

const LIST_CAPACITY: usize = 1 << 20;
// Starts made by this crate leave the host's copy untouched, so it costs address space
// and no memory. Each forked child writes its own copy-on-write copy, reached only by
// raw pointer.
static mut LIST: [MaybeUninit<libc::proc_fdinfo>; LIST_CAPACITY] =
    [MaybeUninit::uninit(); LIST_CAPACITY];
static NEWEST: AtomicU64 = AtomicU64::new(0);

pub(super) fn keep_only_stdio(command: &mut Command, _guard: &crate::start_lock::Guard) {
    // Number the step and fork under the same lock, or another start could make this
    // child's step look old. Only the newest step runs, after any caller-added steps.
    let number = NEWEST.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    // SAFETY: The closure skips old steps or lists and marks descriptors with system
    // calls, without allocation, locking, formatting or panicking after fork.
    unsafe { command.pre_exec(move || keep_stdio_for_step(number)) };
}

fn keep_stdio_for_step(number: u64) -> io::Result<()> {
    if number != NEWEST.load(Ordering::Relaxed) {
        return Ok(());
    }
    // SAFETY: One number belongs to one step. A Command is not Clone, and running its
    // steps needs &mut, so at most one thread of a process can be in the newest step.
    // The host itself gets here only by calling exec on a command already started
    // through this crate.
    let buffer = unsafe { std::slice::from_raw_parts_mut((&raw mut LIST).cast(), LIST_CAPACITY) };
    mark_close_on_exec(buffer)
}

fn mark_close_on_exec(buffer: &mut [MaybeUninit<libc::proc_fdinfo>]) -> io::Result<()> {
    let bytes = std::mem::size_of_val(buffer);
    // SAFETY: getpid has no preconditions. The buffer is aligned, writable storage
    // for bytes bytes, available before this child was forked.
    let listed = unsafe {
        libc::proc_pidinfo(
            libc::getpid(),
            libc::PROC_PIDLISTFDS,
            0,
            buffer.as_mut_ptr().cast(),
            bytes as libc::c_int,
        )
    };
    if listed <= 0 {
        return Err(io::Error::last_os_error());
    }
    let listed = listed as usize;
    if listed >= bytes || !listed.is_multiple_of(size_of::<libc::proc_fdinfo>()) {
        return Err(io::Error::from_raw_os_error(libc::EMFILE));
    }
    for index in 0..listed / size_of::<libc::proc_fdinfo>() {
        // SAFETY: proc_pidinfo initialized these complete entries within the buffer.
        // Pointer access avoids a slice bounds check that could panic after fork.
        let fd = unsafe {
            buffer
                .as_ptr()
                .add(index)
                .cast::<libc::proc_fdinfo>()
                .read()
        }
        .proc_fd;
        if fd <= 2 {
            continue;
        }
        // Mark, never close: the standard library's exec-error pipe must survive
        // until exec so a failed exec can still be reported to the parent.
        // SAFETY: fd came from this child's own descriptor list; F_GETFD reads flags.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
        if flags == -1 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: fd is still open in this child; F_SETFD takes integer flags.
        if unsafe { libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC) } == -1 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs::File, os::fd::AsRawFd};

    #[test]
    fn an_old_step_leaves_descriptors_unchanged() {
        let file = File::open("/dev/null").unwrap();
        let fd = file.as_raw_fd();
        // SAFETY: file owns fd; F_SETFD changes only its descriptor flags.
        assert_eq!(unsafe { libc::fcntl(fd, libc::F_SETFD, 0) }, 0);
        // Hold off concurrent starts so this number stays old.
        let _guard = crate::start_lock::hold();
        let old = NEWEST.load(Ordering::Relaxed).wrapping_sub(1);
        keep_stdio_for_step(old).unwrap();
        // SAFETY: file still owns fd; F_GETFD only reads its descriptor flags.
        assert_eq!(unsafe { libc::fcntl(fd, libc::F_GETFD) }, 0);
    }

    #[test]
    fn a_full_list_fails_before_marking_anything() {
        let file = File::open("/dev/null").unwrap();
        let fd = file.as_raw_fd();
        // SAFETY: file owns fd; F_SETFD changes only its descriptor flags.
        assert_eq!(unsafe { libc::fcntl(fd, libc::F_SETFD, 0) }, 0);
        let mut buffer = Vec::<libc::proc_fdinfo>::with_capacity(1);
        let error = mark_close_on_exec(buffer.spare_capacity_mut()).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::EMFILE));
        // A full list marks nothing before it fails, even when called in the host.
        // SAFETY: file still owns fd; F_GETFD only reads its descriptor flags.
        assert_eq!(unsafe { libc::fcntl(fd, libc::F_GETFD) }, 0);
    }
}
