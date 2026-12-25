//! Install and control user services: launchd agents on macOS and systemd user units on Linux.
//! Describe a service with a typed unit. Apply updates with a policy for running and disabled
//! services, bounded retries, and a health check. Use a recording manager to test changes without
//! contacting the service manager.
//!
//! ```no_run
//! use awna_launch::{Launchctl, Policy, Run, Unit, apply};
//! use std::path::Path;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let home = Path::new("/var/tmp/example/home");
//! // Use the account's password-database entry for account_home, never $HOME.
//! let account_home = Path::new("/var/tmp/example/home");
//! let manager = Launchctl::resolve(None, home, account_home, 501)?;
//! let agents = home.join("Library/LaunchAgents");
//! let unit = Unit::new(
//!     "com.example.alpha",
//!     vec!["/opt/example/bin/alpha".into(), "serve".into()],
//!     Run::KeepAlive,
//! );
//! apply(&manager, &agents, &unit, &Policy::default(), &mut || true)?;
//! # Ok(())
//! # }
//! ```
//!
//! # Limits
//!
//! On macOS a child this crate starts holds only its stdio, and a start can wait on
//! a process started outside `awna-run` at the same moment.
//! Child starts take the lock in `awna-run` 0.2.0 or later. On macOS a child the
//! host starts any other way at the same moment can still inherit a command's pipe
//! and could read its output. A host rules this out by starting its children
//! through `awna_run::run` or `awna_run::spawn` from `awna-run` 0.2.0 or later,
//! linked into the same binary. A host on 0.1.x or a separately loaded dynamic
//! library has a separate lock, so its children can still inherit these pipes.
//! A start blocked in the operating system delays the other starts. The wait to
//! start `launchctl` or `systemctl` is outside the configured command timeout.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod apply;
mod command;
mod launchctl;
mod manager;
mod plist;
mod stand_in;
mod systemctl;
mod systemd;
mod unit;

pub use apply::{
    Applied, ApplyError, Policy, Removed, Rollback, Tries, Wait, apply, plist_path, remove, retire,
    timer_path, unit_path,
};
pub use launchctl::Launchctl;
pub use manager::{Manager, ManagerError, ResolveError, State, parse_disabled, parse_print};
pub use plist::{Platform, render, render_timer};
pub use stand_in::{Call, StandIn};
pub use systemctl::{LINGER_DIR, Systemctl, lingering, parse_masked, parse_show};
pub use unit::{CalendarTime, Kind, Logs, Run, Unit, UnitError, valid_label};
