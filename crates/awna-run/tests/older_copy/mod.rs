use std::{
    io,
    process::{Child, Command},
};

#[path = "../../src/start_lock.rs"]
mod start_lock;

pub fn hold() -> impl Drop {
    start_lock::hold()
}

// A copy of the crate before 0.4.0 takes the lock but passes on inherited descriptors.
pub fn spawn(command: &mut Command) -> io::Result<Child> {
    let _guard = hold();
    command.spawn()
}
