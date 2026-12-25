# Security: kit

**Last reviewed:** 2026-11-23, when `awna-agents` 0.1.0 was added.

## What this system is

A set of libraries that desktop tools link to run AI coding agents as child processes, keep their credentials in the
system keychain, and install background services. Nothing here runs as a service or listens on a network. The worst
outcomes are a library that leaks a secret (into a log, an argument list or a child's environment), lets a child
process outlive its supervisor, or installs a service that runs something it was not asked to; and, for the
repository itself, a private term or a secret published in public history.

## Trust boundaries

| Boundary | What crosses it | Control that holds today | Proven how |
| --- | --- | --- | --- |
| Command results → `awna-app-ui` | command results, rejections, call events, mock entries and title bar tags | rejections are mapped only when they match the payload shape, else passed through unchanged; the mock hook reads only own properties and fails closed for `mustMock` commands; the title bar allows only `header`, `div`, `nav` and `section`; call events carry only `{ id }`, their names are the caller's and any page script can listen or dispatch them, so they are hints, never trust signals; the error message embeds the command's message text, so render it as text, never as HTML; the e2e hook is safe only when the e2e build is never shipped | `ui/test/` |
| Contributor → public `main` | code, messages, tags, ref names | the gate: term check over every object, message and ref name; `scripts/secret-scan.sh` runs gitleaks over every ref's history, every reachable object whole (merges, tags, messages included) and the working tree, and refuses a repo-level gitleaks config | `tests/term_check_test.sh`, `tests/secret_scan_test.sh`; the gate before every land |
| Crate ecosystem → the core packages (`scripts/deps-check.sh`'s list) | dependencies | `scripts/deps-check.sh`: no network client, no `tauri-plugin-*`, no `iroh*` (optional dependencies of dependencies included, through `Cargo.lock`), nothing from outside crates.io and this workspace, no repo-level cargo config; `Cargo.lock` committed, `--locked` everywhere | `tests/deps_check_test.sh` |
| Consumer → `awna-run` | program, arguments, environment, stdin, output paths | the child leads its own process group and its environment is cleared and rebuilt from the caller's pairs; secret values are held zeroized and never shown by `Debug`, and no `Debug` prints input or output bytes; every group signal is sent while the leader is still unreaped, never to the caller's own group or to pid 0 or 1; a failed signal falls back to the leader and a bounded wait; files are opened without following a final link and without blocking, must be regular, and outputs must be the user's own, single-linked and private (0600); on Apple targets every child holds only its stdio: a parent-allocated buffer lists the child's descriptors and marks every descriptor above 2 close-on-exec before exec; a failed, empty or full list or a failed mark refuses the start | `crates/awna-run/tests/`, the unit tests in its `lib.rs`, a security review and an independent verification before release |
| Consumer → `awna-keystore` | items (service, account, label) and secret values | `Secret` is zeroized on drop, has no `Clone`, `Display`, `PartialEq` or `Serialize`, and its `Debug` is redacted; items are checked against fixed character sets and every store refuses a value outside the token characters (Windows, Linux and memory stores also cap values at 3072 bytes), so a value can never end its quoted word on the macOS command line, and that line is refused before anything runs if it would pass 4000 bytes (`security -i` cuts lines at 4095 bytes and runs the rest as another command); accounts hold no `.`, so the Windows credential name `account.service` names one item only; the macOS value goes to `security -i` on stdin only, never argv, with the environment cleared to `HOME`, stdin, stdout and stderr each sent to `/dev/null` where unused; the Linux store refuses a session bus address that is not `unix:`; every store is read back; errors carry the item and a fixed phrase, never a value or a store's own error text, and stored bytes in a keyring error are wiped; every `security` child starts through `awna-run` 0.4.0 and on Apple targets holds only its stdio; it starts under the shared start lock, so no child started through `awna-run` 0.2.0 or later linked into the same binary can inherit the pipe the secret passes through; never a file fallback | `crates/awna-keystore/tests/` (a stand-in `security` records argv, stdin and environment), the unit tests in `src/keyring.rs` over keyring-core's mock store, a live keychain round trip run by hand, a security review and an independent verification before release |
| Consumer → `awna-launch` | unit definitions written to disk and loaded by launchd or the systemd user manager | units are rendered from typed fields, never raw text: labels from a fixed character set, an absolute program, control characters refused; property list text is XML-escaped; a systemd `ExecStart` item holding anything outside a plain set of letters, digits and `/._-+,:=@` is quoted, and every `Environment` value is quoted, with `\`, `"`, `%` (and in `ExecStart` `$`) escaped; three values systemd would refuse or not expand (a nice of 20, Unicode noncharacters, `$` in the program path) are refused; and a log or working directory path holding a character systemd would reinterpret is refused, never escaped; unit files are written 0600 through a temporary file and a rename; every existing file and directory `apply` trusts must belong to the manager's user, and the directories must have no group or other write; a log directory `apply` creates is checked again before a log file is made in it, and a log file that appears meanwhile must be a regular file of that user with one link; a systemd mask link (a link to `/dev/null`) in the units directory counts as disabled and is not written over or deleted; a running service is never stopped by default; `resolve` picks the real `launchctl` or `systemctl` only for the account's own home (`new` and `system` skip that guard) and refuses a stand-in that is, resolves to or hard-links to it (advisory: a copy or a wrapper script passes); lingering is reported, never enabled; every command child starts through `awna-run` 0.4.0 and on Apple targets holds only its stdio; it starts under the shared start lock, so no child started through `awna-run` 0.2.0 or later linked into the same binary can inherit the commands' output pipes | `crates/awna-launch/tests/` (a recording stand-in manager; stand-in `launchctl` and `systemctl` scripts that record argv; unit text compared byte for byte), a live launchd round trip run by hand, a security review and an independent verification before release |
| Consumer → `awna-agents` argument builder | typed options that become a child's argument list | the builder refuses a prompt or tool entry that looks like an option, an empty tool entry, a NUL in any value, a control character in a tool entry, a session id that is not a UUID and a budget that is negative or not finite; an option value that starts with `-` goes out as one `--flag=value` argument | the argument tests in `crates/awna-agents/tests/` |
| Agent output → `awna-agents` | untrusted model and tool text | parsed as data only, never evaluated or passed to a shell; `serde_json`'s nesting limit stays on; identifier-like fields (permission mode, error category, model id, session id, result subtype) are kept only when they match a fixed pattern; numbers are range-checked | its tests |
| Requester text, model output and attachment metadata → `awna-intake` | untrusted text from whoever sends an item, and untrusted triage and proposals from a model | every text field has a byte cap and refuses control and bidirectional-format characters; names, slugs, references and content types are checked against fixed rules; at submission, attachments are checked against count and byte caps, the content-type allowlist and its extension match; deserialized metadata is checked for syntax, counts, sizes, the screenshot rule and duplicate names; snapshot strings and object keys follow the block character rule; deserializing refuses unknown fields and any value that breaks a rule, so an invalid item can't be built from JSON; item input and model output are size-capped before parsing through redacting from_json entries; the status machine refuses every move outside its table | `crates/awna-intake/tests/`, the conformance suite, a security review and an independent verification before release |
| Database URL and stored rows → `awna-intake-pg` | database credentials, untrusted stored items and attachment files | the URL comes only from a named environment variable and is never printed; only loopback or socket targets; every value is bound, never formatted into SQL; each change is one transaction with the item row locked; stored rows are parsed and validated on read, and a bad row is an opaque error; the exporter writes `<index>-<name>` with `create_new` and private modes into a new directory; errors never print item text | `crates/awna-intake-pg/tests/`; the database suite runs on a scratch database before release |
| Kit tag → a consumer's vendored `awna-gate` | the library's files, copied into another repository | `gate/vendor.sh` copies the `gate/` tree of a release tag, never the working tree, refuses a tag whose tree holds a link, a submodule, a `.gitattributes`, a `PIN`, an odd name or a `VERSION` that disagrees, checks the copy's git tree against the tag before swapping it in, and writes `PIN` with the tag and tree; `gate_run` recomputes the copy's tree in a throwaway repository with no user or system configuration and fails before any step on any difference | `tests/gate_vendor_test.sh`, a security review and an independent verification before release |
| Consumer → its remote's `refs/green/*` | two refs | leased pushes; one run at a time per repository on this host, best effort; the leased pushes keep two runs from overwriting each other's refs; the scratch clone keeps git commands inside the check's tree from writing the root's configuration, refs or hooks; it is not a sandbox: the check runs with the caller's user and environment and can read and write anything the caller can, the root repository included; it can read every object in the root's object store through the clone's alternates; only run it on a `main` you would run on your own machine; a fingerprint tripwire covers the common `config` and `config.worktree`, the root's own `config.worktree` and `.git` file (when it is a regular file), the git directory's `commondir` and `gitdir` files (present or missing), `$common/hooks` and the active hooks directory (every entry, file checksum, whether each file is executable by the caller and symlink target, with missing files and directories recorded; a symlinked hook is recorded by its target text and, when it resolves to a file, by that file's checksum and executable state; a symlinked hooks directory is walked through its link), and refuses further git calls after a detected change; it does not cover files pulled in by `include.path` or anything else the check can write as the caller; 75 never pushes anything | `tests/gate_verify_main_test.sh`, a security review and an independent verification before release |

## Data classes

| Class | Examples | Where stored | Exposure impact | Retention |
| --- | --- | --- | --- | --- |
| Consumers' credentials | API tokens a consumer stores through `awna-keystore` | the consumer's system keychain, never this repo | full compromise of that account | the consumer's policy |
| The private term list | words the repo must not contain | each gate host's config directory, outside the repo | names private work | kept by its owners |

## Where secrets live

The repository holds no secret and its gate needs none. Tests use invented values only.

## Entry points that take untrusted input

- `awna-agents`: streamed agent output, line by line (from its first release).
- `awna-intake`: item text, attachment metadata and model output (from its first release).
- `awna-intake-pg`: the database URL, stored rows and exported files (from its first release).
- `awna-run`, `awna-keystore`, `awna-launch`: their public APIs, called by consumers (from each first release).
- `scripts/*.sh` and `gate/*.sh`: run by contributors on their own checkout; they read the repo, the term list and
  cargo's output; `gate/verify-main.sh` checks the given remote's `main` in a scratch clone and pushes only
  `refs/green/main` and `refs/green/frozen` to the remote it is given; `gate/vendor.sh` also reads a local release tag and writes the destination it is given. `gate/lib.sh` runs only the step commands its consumer's own script registers, never `eval`, with
  stdin from `/dev/null`; each step's output goes to a log in a private temporary directory, kept only when the gate
  is not green, so a step that prints a secret leaves it in that log as it would on a terminal.

## External integrations

The optional `gate/verify-main.sh` uses git to fetch and push to a consumer-configured remote.
`awna-intake-pg` reaches Postgres only through a loopback target or Unix socket.
The core packages make no network calls; cargo fetches dependencies from crates.io at build
time. `awna-keystore` talks to the operating system's password store: `/usr/bin/security` on macOS, the Credential
Manager API on Windows, and the Secret Service over the local D-Bus session on Linux (a `DBUS_SESSION_BUS_ADDRESS` that
names anything but `unix:` sockets is refused, since the D-Bus library can also reach a TCP address or run a program).

## Supply chain

- Lockfile committed and every cargo step runs `--locked`: yes.
- `ui/pnpm-lock.yaml` is committed, holds only npm registry packages, allows no install script, and is installed with `--frozen-lockfile`; the package has no install-time script; the gate checks that its committed `dist/` is clean, holds only regular files, and equals a fresh build.
- GitHub Actions: none; the gate runs locally before each land.
- Dependencies: crates.io and this workspace only, checked by `scripts/deps-check.sh`. `awna-agents` takes `serde_json`,
  which builds `itoa`, `memchr`, `serde_core` and `zmij`; `Cargo.lock` also lists crates `serde_json`
  declares only for a target that never matches, which are never built.
- Gate: gitleaks (blocking), the term check (blocking), the dependency check (blocking).

## Known gaps and accepted risks

| Gap | Why accepted | Accepted by | Revisit |
| --- | --- | --- | --- |
| the check runs the remote's code with the caller's environment | it is the consumer's own gate | the maintainers | when a consumer runs it for a repository with outside committers |
| The forbidden-crate list matches exact names and two prefixes, not every networking crate | it mirrors what consumers forbid today; widening it is a design change. Re-checked against `serde_json`'s tree on 2026-11-23: no networking crate in it | the maintainers, 2026-11-23 | when a package takes a dependency that does I/O |
| No advisory scan (`cargo audit` or `cargo deny`) yet | macOS builds resolve only `libc`, `zeroize`, `keyring-core`, `log`, and `serde_json` with the four small crates it builds; `awna-keystore`'s Windows and Linux stores bring the platform API crates (7 on Windows) and a pure-Rust D-Bus and crypto stack (101 on Linux; 121 external crates in `Cargo.lock` in all, none a network client by name, checked by `scripts/deps-check.sh`); the gate hosts have no advisory tool | the maintainers, 2026-11-23 | before the first release that ships to outside users, or when a gate host gains an advisory tool |
| `awna-keystore`: on macOS a child the host starts outside `awna_run::run` or `awna_run::spawn` from `awna-run` 0.2.0 or later linked into the same binary at the same moment can still inherit the pipe the secret passes through and could read it; a separately loaded dynamic library has its own lock; starts take the shared lock, so a start blocked in the operating system delays the others; the macOS `security` call has no timeout (a locked keychain can wait on a prompt); the standard library's output buffer and the keyring stores may leave unwiped copies of a value; `find` returns any non-empty text, so a consumer that needs the token rule checks `storable` itself; the Windows store has no label and holds at most 1,280 characters; the Linux store sets a label only when it creates an item; Linux needs a running Secret Service, else `NoStore`; an item written through `/usr/bin/security` trusts that program, so any process of the same user can read it through it without a prompt | the same behaviour as the stores it replaces; each is documented in the crate | the maintainers, 2026-11-23 | when a consumer needs any of them closed |
| The gate builds only the host's target, so `awna-keystore`'s Windows and Linux code is checked by hand (`cargo check --target` for each) before a release, not on every land | the gate hosts' pinned toolchain has no other targets installed | the maintainers, 2026-11-23 | when the gate hosts gain the targets |
| `awna-run`: a descendant that leaves the child's group, outside Apple targets a file descriptor the host opened without close-on-exec, the caller's controlling terminal, a link in a parent directory of an output path, and copies of a secret inside the standard library's command builder are outside its control; on macOS a child started outside `run` or `spawn` at the same moment can inherit and read a pipe, and a child started by an older copy can still take a host pipe or socket; a copy of 0.1.x, or one in a separately loaded dynamic library, has a lock of its own; a start blocked in the operating system delays the others; every Apple start uses an exec-error pipe that a child started outside the crate can inherit, delaying even an absolute-path start; Apple starts use `fork` and `exec` instead of `posix_spawn`, about twice as long (roughly 1.3 ms against 0.7 ms, measured), and a forked child can make a host's released `flock` look held; a host's `fork` without `exec` while a start or a `pipe` call is in flight leaves the lock held in the forked copy | each is documented in the crate's Limits; a host rules out the shared pipes by starting every child through `run` or `spawn` from 0.4.0 or later linked into the same binary and making its own pipes with `awna_run::pipe`; a host that must start a child some other way makes sure it inherits only the descriptors meant for it (on Apple targets, the `POSIX_SPAWN_CLOEXEC_DEFAULT` flag of `posix_spawn`), because that start does not take the lock; Apple children keep only stdio; directory-relative opens remain outside this release | the maintainers, 2026-12-25 | when a consumer needs any of them closed |
| `awna-launch`: on macOS a child the host starts outside `awna_run::run` or `awna_run::spawn` from `awna-run` 0.2.0 or later linked into the same binary at the same moment can still inherit and read a command's output pipes; a separately loaded dynamic library has its own lock; a start blocked in the operating system delays the others, and the wait to start `launchctl` or `systemctl` is outside the configured command timeout; the systemd path is proven against a stand-in `systemctl` only (no gate host runs a Linux user session), calendar runs are refused and interval runs use a timer unit, and on Linux only a masked unit counts as disabled, so a unit the user turned off with `systemctl --user disable` is started again by the next `apply` | the unit text and the `systemctl` semantics were checked against systemd's documentation and source in this release's review, and the three values found there that systemd would refuse are refused when rendering; refusing calendar runs is explicit, not silent; the disable rule is documented on `Policy::keep_disabled` | the maintainers, 2026-11-23 | before a consumer first installs a unit on Linux |
| `awna-run`: a host that ignores SIGCHLD or reaps children itself loses the reap-before-signal guarantee | documented; the run then ends `Unfinished` rather than signalling a group it cannot vouch for | the maintainers, 2026-11-23 | at the next review |
| The argument builder can't stop a consumer passing untrusted text as a tool entry (the agent CLI splits an entry on commas and spaces, so one entry can name several tools) or as a positional prompt (which the CLI could read as a subcommand) | the builder documents both, and consumers own their inputs | the maintainers, 2026-11-23 | if a consumer needs to build tool lists from untrusted text |
| The gate runs the candidate commit's own code (its scripts, tests, build scripts and Rust tests) with the gate host's user and network | only maintainers' commits are gated; an outside contribution is read before it is run | the maintainers, 2026-11-23 | before the gate runs anything not authored here |
| The gate's steps and toolchain versions come from the commit under test, so a commit can weaken its own gate | the same: commits are the maintainers' own, and every land runs with `KIT_STRICT=1` | the maintainers, 2026-11-23 | the same |
| The term check prints the path of a file that names a term, and does not read author or committer identities | gate output stays on the host that ran it | the maintainers, 2026-11-23 | if gate output is ever published |
| An inline `gitleaks:allow` marker silences that line | a visible, reviewable opt-out | the maintainers, 2026-11-23 | at the next review |

## Who to tell

| Situation | Contact | How |
| --- | --- | --- |
| A secret or private term in public history | the maintainers | a private security advisory on the repository; rotate first, then purge |
| A vulnerability in a package | the maintainers | a private security advisory on the repository |

## Change log

- 2026-11-23: created with the workspace and its gate.
- 2026-11-23: `awna-run` 0.1.0: its boundary row, the advisory-scan gap revisited for its two dependencies, and its
  accepted limits.
- 2026-11-23: `awna-keystore` 0.1.0: its boundary row, the operating-system stores under external integrations, the
  advisory-scan gap revisited for its dependencies, and its accepted limits.
- 2026-11-23: `awna-agents` 0.1.0: the argument builder's and the output parser's boundaries, and its first
  dependency under supply chain.
- 2026-11-24: `awna-gate` 0.1.0: the vendored copy's boundary (the tag, the copy and its pin), and `gate/*.sh` among the
  entry points.
- 2026-12-05: `awna-keystore` 0.2.0: its boundary row. The macOS value is bounded by the 4,000-byte `security -i` line,
  no longer by `MAX_SECRET`.
- 2026-12-24: `awna-run` 0.1.2: starts are serialized so one run's child cannot hold another's pipe; on macOS a pipe
  can still be shared in either direction with a child started any other way at the same moment.
- 2026-12-25: `awna-run` 0.2.0, `awna-keystore` 0.2.1 and `awna-launch` 0.3.1 share one start lock across copies
  linked into the same binary through `run` and `spawn`; macOS pipes can still pass to children started any other
  way, including the pipe a secret passes through. A start blocked in the operating system delays the others.
- 2026-12-25: `awna-run` 0.3.0 adds `awna_run::pipe` under the start lock without handing the lock out; a
  host that starts a child its own way makes its pipes with it, and that child must inherit only the
  descriptors meant for it.
- 2026-12-25: `awna-run` 0.4.0 keeps only stdio in every Apple child, failing closed if listing or marking
  descriptors fails; `awna-keystore` 0.2.2 and `awna-launch` 0.3.2 use it. Record the fork/exec cost,
  transient shared-file locks and exec-error pipe wait; older copies and other start paths still need the start lock.
