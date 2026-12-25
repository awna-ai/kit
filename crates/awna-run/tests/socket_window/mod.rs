use std::{
    cell::RefCell,
    sync::mpsc::{Receiver, Sender},
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Call {
    Socket,
    Accept,
}

struct Window {
    call: Call,
    opened: Sender<()>,
    close: Receiver<()>,
}

thread_local! {
    static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) };
}

fn hold(call: Call, fd: libc::c_int) {
    if fd < 0 {
        // Do not touch thread-local state or errno after a failed system call.
        return;
    }
    let window = WINDOW.with(|window| {
        let mut window = window.borrow_mut();
        if window.as_ref().is_some_and(|window| window.call == call) {
            window.take()
        } else {
            None
        }
    });
    if let Some(Window { opened, close, .. }) = window {
        let _ = opened.send(());
        let _ = close.recv_timeout(Duration::from_secs(10));
    }
}

// The statically linked standard library resolves these symbols before libc's.
#[unsafe(no_mangle)]
extern "C" fn socket(domain: libc::c_int, kind: libc::c_int, protocol: libc::c_int) -> libc::c_int {
    // SAFETY: RTLD_NEXT looks up the next definition of the NUL-terminated symbol.
    let symbol = unsafe { libc::dlsym(libc::RTLD_NEXT, c"socket".as_ptr()) };
    if symbol.is_null() {
        std::process::abort();
    }
    // SAFETY: The resolved socket symbol has this C ABI and signature.
    let real_socket = unsafe {
        std::mem::transmute::<
            *mut libc::c_void,
            unsafe extern "C" fn(libc::c_int, libc::c_int, libc::c_int) -> libc::c_int,
        >(symbol)
    };
    // SAFETY: The arguments are forwarded unchanged from the C caller.
    let fd = unsafe { real_socket(domain, kind, protocol) };
    hold(Call::Socket, fd);
    fd
}

#[unsafe(no_mangle)]
extern "C" fn accept(
    socket: libc::c_int,
    address: *mut libc::sockaddr,
    length: *mut libc::socklen_t,
) -> libc::c_int {
    // SAFETY: RTLD_NEXT looks up the next definition of the NUL-terminated symbol.
    let symbol = unsafe { libc::dlsym(libc::RTLD_NEXT, c"accept".as_ptr()) };
    if symbol.is_null() {
        std::process::abort();
    }
    // SAFETY: The resolved accept symbol has this C ABI and signature.
    let real_accept = unsafe {
        std::mem::transmute::<
            *mut libc::c_void,
            unsafe extern "C" fn(
                libc::c_int,
                *mut libc::sockaddr,
                *mut libc::socklen_t,
            ) -> libc::c_int,
        >(symbol)
    };
    // SAFETY: The caller provides the same address storage required by real accept.
    let fd = unsafe { real_accept(socket, address, length) };
    hold(Call::Accept, fd);
    fd
}

pub fn arm(call: Call, opened: Sender<()>, close: Receiver<()>) {
    WINDOW.with(|window| {
        *window.borrow_mut() = Some(Window {
            call,
            opened,
            close,
        })
    });
}
