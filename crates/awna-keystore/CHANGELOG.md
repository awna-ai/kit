# Changelog: awna-keystore

This package is versioned on its own. Its releases are tagged `awna-keystore-vX.Y.Z` (for example `awna-keystore-v0.1.0`).

## 0.2.2 - 2026-12-25

- Use `awna-run` 0.4.0 so on Apple targets each `security` child holds only its stdio, leaving behind
  every other host descriptor, including a socket opened or accepted at the same moment. Starts now
  use `fork` and `exec`; a child started outside the crate can still inherit the secret pipe.

## 0.2.1 - 2026-12-25

- Start every `security` child through the start lock in `awna-run` 0.2.0 or later, so on macOS a child
  started through `awna_run::run` or `awna_run::spawn` linked into the same binary cannot inherit the pipe
  the secret passes through. A host starting a child any other way at the same moment can still let it
  inherit and read that pipe. A host on 0.1.x or a separately loaded dynamic library has a separate lock,
  so its children can still inherit these pipes. A blocked start delays the other starts.

## 0.2.0 - 2026-12-05

- The macOS store takes any token value whose whole `security -i` line fits 4,000 bytes (3,764 to 3,953 bytes of
  value, by the length of the item's names), where it refused one over 3,072 bytes before.
- `SecurityCli::MAX_LINE` is public.
- The Windows (1,280 characters), Linux and memory stores keep `MAX_SECRET` (3,072 bytes).

## 0.1.0 - 2026-11-23

- `Secret`, wiped on drop, redacted in `Debug`, and never cloned or displayed; `storable`, the rule every store
  applies before it writes (token characters, at most `MAX_SECRET`, 3072, bytes; the Windows store also refuses a
  value over 1,280 characters).
- `Item`: a service, an account and a label of its own, each checked against a fixed character set; an account holds
  no `.`, so the Windows credential name `account.service` stays unique.
- The `CredentialStore` trait: find, exists, store (read back before it succeeds) and delete; errors that never hold
  a value or a store's own error text.
- `SecurityCli`, the macOS keychain through `security -i`, with the value on stdin only and the environment cleared
  to `HOME`; the Windows Credential Manager (kept on this computer) and the Linux Secret Service (each item with its
  own label, over a local session bus only) through keyring-core; `MemoryStore` for tests.
- `system()`, which picks this computer's store and never falls back to a file.
