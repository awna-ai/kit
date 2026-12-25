# Changelog: awna-run

This package is versioned on its own. Its releases are tagged `awna-run-vX.Y.Z` (for example `awna-run-v0.1.0`).

## 0.4.0 - 2026-12-25

- On macOS every child started by `run` or `spawn` holds only its stdin, stdout and stderr,
  even when the host opens or accepts a socket at the same moment. A descriptor passed on purpose
  no longer arrives unless it is one of those three. A failed descriptor list or mark refuses the start.
- Starts on macOS now use `fork` and `exec`, about twice as long (roughly 1.3 ms against 0.7 ms,
  measured) in a small process, more in a host with many memory regions. While forked, a child can
  make a host's released `flock` look held. Every start now uses an exec-error pipe, so a child
  started outside the crate can delay even an absolute-path start.
- Keep the start lock and `pipe`: older copies and children started another way can still inherit
  descriptors. Reused commands share one descriptor list per copy of the crate; only its newest added
  step scans it.
- On macOS a start now fails with `Operation not permitted` in a host sandbox that denies a process
  information about itself. In a host that ignores SIGCHLD or reaps children itself, a missing program
  or folder can panic inside the standard library. The Limits have the detail.

## 0.3.0 - 2026-12-25

- Add `pipe` for a host that needs its own pipe. It makes the pipe under the start lock so a child started
  through `run` or `spawn` cannot inherit it by accident on macOS. The lock itself is still never handed out.
- Document how a host that starts a child its own way keeps unintended descriptors out of that child, using
  `POSIX_SPAWN_CLOEXEC_DEFAULT` with `posix_spawn` on Apple targets.

## 0.2.0 - 2026-12-25

- Add `spawn` for a host or package that needs `Command` itself. It starts a child under the same lock as `run`
  without supervising it.
- On Apple targets every copy from this version on shares one start lock through a merged weak symbol, even when
  packages are pinned at different tags. Copies of 0.1.x keep their own lock. Children started any other way and
  pipes made outside the crate remain outside this protection.

## 0.1.2 - 2026-12-24

- Serialize pipe creation and child starts so a run on macOS keeps its captured output when another run starts
  beside it, including when stderr shares stdout. A pipe can still pass between a run and a child started outside
  this copy of the crate; the Limits say how a host avoids it.
- A stop set while a run waits for its turn starts nothing.

## 0.1.1 - 2026-12-05

- Require `libc` 0.2.191 or later, the first release that defines `F_SETNOSIGPIPE` for Apple targets. With an
  older `libc`, the crate did not build on macOS.

## 0.1.0 - 2026-11-23

- The supervisor `run`: one child in its own process group, with an environment rebuilt from the caller's pairs;
  stdin, stdout, stderr and kill policies, a stop flag and a tick callback; every group signal sent while the leader
  is still unreaped.
- File destinations are opened without following a final link and without blocking, and must be regular files;
  an output must also be the caller's own, have one link and be private, else the run does not start.
- `Debug` never prints a secret, nor any input or output bytes.
- `find_program`, which skips relative and empty search entries.
