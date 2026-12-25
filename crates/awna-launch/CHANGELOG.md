# Changelog: awna-launch

This package is versioned on its own. Its releases are tagged `awna-launch-vX.Y.Z` (for example `awna-launch-v0.1.0`).

## 0.3.2 - 2026-12-25

- Use `awna-run` 0.4.0 so on Apple targets each command child holds only its stdio, leaving behind
  every other host descriptor, including a socket opened or accepted at the same moment. Starts now
  use `fork` and `exec`; a child started outside the crate can still inherit the command's output pipes.

## 0.3.1 - 2026-12-25

- Start `launchctl` and `systemctl` through the start lock in `awna-run` 0.2.0 or later, so on macOS
  children started through `awna_run::run` or `awna_run::spawn` linked into the same binary cannot inherit
  the command's output pipes. A host starting a child any other way at the same moment can still let it
  inherit and read a pipe. A host on 0.1.x or a separately loaded dynamic library has a separate lock, so
  its children can still inherit these pipes. A blocked start delays the other starts. The wait to start
  `launchctl` or `systemctl` is outside the configured command timeout.

## 0.3.0

- Run Linux interval units as a oneshot service plus a timer. `apply` enables the timer; `remove` disables it and deletes both files.
- Add `render_timer` and `timer_path` for companion timer units.
- `Systemctl` asks systemd whether a timer exists when reading state, checking masks and unloading a unit.
- An empty Linux unit file counts as a mask, so `apply` without `keep_disabled` now refuses it as unsafe, and an existing log file must have one link.
- On Linux the label owns `<label>.timer`: `apply` deletes one beside a unit with no timer, and `remove` deletes it.

## 0.2.0

- Render systemd user service units, and add a systemctl manager with a stand-in for tests.
- `Manager` gains `platform`, so `apply`, `remove` and `retire` write and remove the platform's own unit file.
- Add `lingering`, which reports whether a Linux user's services outlive a logout. The kit never enables it.
- Breaking: `Manager::platform` is a new required method, and `UnitError` gains `Unsupported` and is now `#[non_exhaustive]`.
- A log file that appears between the check and its creation is accepted only when it is a regular file of the manager's user with one link, and a log directory `apply` creates is checked again before use.
- A Linux `KeepAlive` unit has no start rate limit, a mask link in the units directory counts as disabled and is never deleted, and values systemd would refuse are refused when rendering.

## 0.1.0

- Add a typed service unit with validation.
- Render launchd property lists.
- Add the Manager trait, a launchctl manager, and a recording stand-in.
- Apply service changes with policies to skip unchanged services, keep disabled services disabled, and protect running services, plus bounded unload waits and load retries, rollback, a health check, and ownership checks on the files it trusts.
- Remove a service or retire a list of older service labels.
