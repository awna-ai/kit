# kit: decisions

Newest last. Each decision says what was chosen and why.

## D1: one repository, separate packages

One public repository holds every package, but each package has its own version, `CHANGELOG.md` and tag
`<package>-vX.Y.Z`. A tool pins only the packages it uses, each at its own tag, so a change to one package never moves
another's pin. One repository keeps one gate, one term check and one place to look.

## D2: public hygiene

The repository names no product, person or private term, and code arrives as a fresh commit, never with the history of
the project it came from. A private term list, checked by `scripts/term-check.sh` over every file, path, object,
commit and tag message and ref name, enforces it; the list stays out of the repository.

## D3: parsing apart from spawning

`awna-agents` parses agent output and builds argument lists with no process code; `awna-run` spawns and supervises
processes with no agent parsing. A consumer that forbids process code in its parsers can take one without the other.

## D4: no network client in the four core packages

`awna-run`, `awna-agents`, `awna-keystore` and `awna-launch` resolve none of `reqwest`, `hyper`, `ureq`, `isahc`,
`surf`, `attohttpc`, any `tauri-plugin-*` or any `iroh*` crate, by any route: normal, build or dev dependency, on any
target, under any feature. Consumers that must stay offline unify features across their whole workspace, so even an
optional dependency would reach them. The same check refuses a dependency from outside crates.io and this workspace,
which a consumer could not audit the same way. `scripts/deps-check.sh` enforces both. A later package that needs HTTP
lives apart from these four.

## D5: ranges, not exact pins; one toolchain

Dependencies take caret ranges (`libc = "0.2"`, `zeroize = "1"`) and enable no optional `serde_json` features, so
consumers that pin different patch versions or features can all resolve the kit. Edition 2024, resolver 3; the minimum
supported Rust is 1.99.0, which `rust-toolchain.toml` also pins for the gate, and the gate builds with it explicitly.

## D6: the gate's exit contract

`scripts/ci-local.sh` exits 0 green, 1 red, 2 on usage or an internal error, and 75 when this host cannot run a step
under `KIT_STRICT=1` (a missing tool, toolchain or term list). 75 is never green: whoever runs the gate tries another
host. Without `KIT_STRICT=1` missing tools are skipped and counted, which suits an outside contributor.

## D7: awna-intake joins the no-network list

`awna-intake` is linked by tools that must stay offline, so `scripts/deps-check.sh` checks it with the same rule as
D4. It holds types and traits only; a store that needs a database client lives in a separate package.

## D8: the intake store is its own package, local database only

`awna-intake-pg` holds the database client (sqlx, Postgres only, the tokio runtime, no TLS, no `json`, `macros` or
`migrate` features), so `awna-intake` stays on the D7 list and a tool that only needs the types never resolves a
database crate. Its CLI is how a tool that must not link a database reaches the store. With no TLS, it connects only
to this machine (loopback or a Unix socket); a remote server is reached through a tunnel. It is not on the
no-network list.

## D9: awna-app-ui, the npm package in ui/

`awna-app-ui` is TypeScript only for now. The Rust half (one IPC error type with generated bindings)
waits until a consumer asks for it and would be its own package. Its peers are `vue`, `@tauri-apps/api`
and the optional `tabler-vue`; nothing imports the last at runtime or in types. Theme storage
matches its contract structurally; a consumer's typecheck proves the match. It ships no component
that tabler-vue owns.

The built `dist/` is committed and is what a consumer installs. The package has no `prepare` or
other install-time script, so a consumer's install runs nothing and fetches no build tools (a git
dependency with `prepare` was built by pnpm through an unpinned `npm install`, because the lockfile
is not at the repo root). The gate's `scripts/ui-dist-check.sh` rebuilds `dist/` into a scratch
directory and fails when the committed copy differs, and when `ui/dist` is not committed exactly as
built (uncommitted, untracked or ignored files, a symlink or an executable file), so a commit that
passes the gate carries the output of its own source.
It is consumed as a git dependency at its tag `awna-app-ui-vX.Y.Z`, never published to a registry.
A consumer that wants a fixed build should pin the tag's commit rather than its name, since a tag can move.

## D10: one start lock per process

A package that starts a child does it through `awna-run`, using `spawn` when it needs to configure `Command`
itself. On Apple targets a weak symbol merges the lock's storage into one word per process, because each package
tag is its own source and a consumer can link several copies of `awna-run`. The symbol name and its zeroed,
four-byte layout are a contract between releases from 0.2.0 on. Changing either needs a new name and leaves old
copies with a separate lock; a copy in a separately loaded dynamic library also has its own, since the
linker can only merge copies in one binary. Other Unix targets keep a static mutex; Linux and the BSDs create
close-on-exec pipes in one step. A child started any other way remains the host's responsibility, and so
does a pipe made outside the crate. A host that needs its own pipe makes it with `awna_run::pipe`, which
holds the same lock; the lock itself is never handed out.

## D11: a child holds only its stdio on macOS

Every `run` and `spawn` adds a `pre_exec` step that lists the forked child's own descriptors with
`proc_pidinfo(getpid(), PROC_PIDLISTFDS, ...)` after stdio is set up and marks every descriptor above 2
`FD_CLOEXEC`. It marks rather than closes so the standard library can still report a failed exec through
its error pipe. A descriptor the host meant to pass must be stdin, stdout or stderr. Other targets are unchanged;
non-macOS Apple targets cannot all fork, so this step is macOS only.

The child does this because macOS opens and accepts sockets before marking them close-on-exec, and a lock
cannot cover connections opened by other libraries. One static list per linked copy of the crate has
`1 << 20` uninitialized entries, reached only through a raw pointer. Starts made by this crate leave the
host's copy untouched, so it costs address space and no memory; each forked child writes its own copy-on-write
copy. An atomic number identifies the newest step; older steps return immediately, before any system call,
so only one scans per copy of the crate, after any caller-added steps. Two pinned tags linked into one binary
have two lists and two counters, which is safe because the shared start lock covers both.
One number belongs to one step. A `Command` is not `Clone`, and running its steps needs `&mut`, so at most one
thread of a process can be in the newest step. The host itself gets here only by calling `exec` on a command
already started through this crate.
The number is taken and the child forked under one hold of the start lock: otherwise another thread's start
could make this child's step look old and leave its descriptors unmarked. The step takes the lock's guard
to require that order. The child only calls system calls, without allocation, locking, formatting or panicking.
A failed, empty or full list, or a failed mark, refuses the start. The child of a `spawn` call holds only
its stdin, stdout and stderr. The step that does this works for this call only: starting the same command
again any other way (`Command::spawn`, `status`, `output`, `exec`) can pass on what the host holds.

Use `pre_exec`, not a separate `posix_spawn` path with `POSIX_SPAWN_CLOEXEC_DEFAULT`: a `Command` does not
give its stdio back, so `spawn` could not use that path, and two ways to start would each need their own proof.
A start uses `fork` and `exec` instead of `posix_spawn`: roughly 1.3 ms against 0.7 ms measured in a small
process, and more with many memory regions (14 ms with 20,000 regions, measured), all while the start lock
is held. Until exec, the forked copy runs the host's `pthread_atfork` handlers and carries its signal handlers.
It shares every open file of the host, so an `flock` the host has just let go of can look held. A host that
ignores SIGCHLD or reaps children itself can make a start whose program or folder is missing panic inside the
standard library instead of returning an error (measured with SIGCHLD ignored). A host sandbox that denies
a process information about itself makes every start fail with `Operation not permitted`.
Every start reports a failed exec through a pipe, so a process started outside the crate at the same
moment that holds that pipe can delay any start; an absolute program path no longer avoids the wait.
The start lock, its symbol and `pipe` stay unchanged: older copies and children started another way can
still take a pipe or socket made at the same moment.
