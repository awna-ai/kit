use std::{
    cell::RefCell,
    sync::mpsc::{Receiver, Sender},
    time::Duration,
};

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

pub fn arm(opened: Sender<()>, close: Receiver<()>) {
    WINDOW.with(|window| *window.borrow_mut() = Some((opened, close)));
}
