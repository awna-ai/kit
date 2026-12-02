# awna-app-ui

Small Tauri + Vue helpers beside tabler-vue. This package owns command calls, backend injection,
end-to-end mocks, command-backed theme storage, and a title bar drag region. It ships no component
that tabler-vue already owns.

## Install

```sh
pnpm add 'github:awna-ai/kit#awna-app-ui-v0.1.0&path:/ui'
```

Install the peers `vue` (^3.5) and `@tauri-apps/api` (^2) in the app. `tabler-vue`
(>=0.1.0 <0.2) is an optional peer. This git dependency builds ESM JavaScript and declarations with
`tsc` through `prepare` on install. pnpm refuses to prepare a git dependency that is not on the
app's `allowBuilds` list, and an install that skips `prepare` has no `dist/` to import. The key is
the package name, `@`, and the archive URL of the tag's full commit, with the package path:

```yaml
# pnpm-workspace.yaml
allowBuilds:
  'awna-app-ui@https://codeload.github.com/awna-ai/kit/tar.gz/<full commit of the tag>#path:/ui': true
```

`git ls-remote https://github.com/awna-ai/kit 'awna-app-ui-v0.1.0^{}'` prints that commit (the `^{}`
asks for the commit an annotated tag points at). The package is consumed at its git tag, never from
a registry.

## Command calls and errors

`createCall` returns a generic `Call`; its optional `invoke` has the `Invoke` signature and defaults
to the Tauri API. It forwards arguments and invoke options unchanged, with no retries or timeout.

```ts
import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import { ApiError, createCall, isApiErrorPayload } from 'awna-app-ui'
import type { ApiErrorPayload, Call, CallEvents, CreateCallOptions, Invoke } from 'awna-app-ui'

const events: CallEvents = { call: 'command-call', settled: 'command-settled' }
const invoke: Invoke = tauriInvoke
const options: CreateCallOptions = { invoke, events }
const call: Call = createCall(options)
try {
  const result = await call<string>('ping', { value: 'hello' })
  console.log(result)
} catch (error) {
  if (error instanceof ApiError) console.log(error.status, error.command, error.serverMessage)
  if (isApiErrorPayload(error)) {
    const payload: ApiErrorPayload = error
    console.log(payload.status)
  }
}
```

`isApiErrorPayload` accepts only an object with its own integer `status` from 100 to 599 and its own
string or null `message`; arrays are refused. Matching rejections become `ApiError`, an `Error`
whose message is `ping failed (403): message` when a non-empty server message exists. A null payload
message becomes an undefined `serverMessage`. Other rejections pass through as the same value.
`new ApiError(403, 'ping', 'message')` constructs the same error directly.

When events are supplied, names must be non-empty and different. In a host with `dispatchEvent`,
each call emits a `CustomEvent` before invoking and a settled event in `finally`, both with
`detail: { id }`. IDs start at 1 for each `createCall` result. Without events, nothing is dispatched.

## Backend injection

`defineBackend` creates a fresh `BackendSlot<B>` with a named symbol key. Provide once in an app
or a parent component's setup, then inject in setup or `app.runWithContext()`.

```ts
import { createApp } from 'vue'
import { defineBackend } from 'awna-app-ui'
import type { BackendSlot } from 'awna-app-ui'

const slot: BackendSlot<{ ping(): string }> = defineBackend('example-app')
const app = createApp({})
slot.provideBackend({ ping: () => 'ok' }, app)
app.runWithContext(() => slot.useBackend().ping())
// In parent setup: slot.provideBackend(backend)
// In child setup: const backend = slot.useBackend()
```

An empty slot name throws `TypeError`; a missing backend throws `example-app: no backend was provided`.
Slots never share a backend just because they share a name.

## End-to-end builds

`withE2eMocks` reads `globalThis.__wdio_mocks__` freshly on every call, or uses a supplied `table`
reader. An own function entry receives the arguments and replaces the command, including asynchronous
results. Inherited names never count. `mustMock` decides which commands must fail closed without a
mock instead of reaching a real command. Other commands forward all arguments to the real invoke.

```ts
import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import { createCall, withE2eMocks } from 'awna-app-ui'
import type { E2eMockOptions, MockTable } from 'awna-app-ui'

const mustMock: E2eMockOptions['mustMock'] = command => command === 'save_theme'
const invoke = import.meta.env.VITE_E2E === 'true'
  ? withE2eMocks(tauriInvoke, { mustMock })
  : tauriInvoke
const call = createCall({ invoke })

const table: MockTable = { ping: async args => args }
const testInvoke = withE2eMocks(tauriInvoke, { mustMock, table: () => table })
```

The package cannot strip the hook itself. The app's build-time constant drops the conditional hook
from production bundles; the app should check its shipped bundle for the `__wdio_mocks__` lookup.
The module never imports a test plugin.

## Theme storage

`tauriThemeStorage<S>` returns `CommandThemeStorage<S>`, structurally compatible with tabler-vue's
`ThemeStorage` when `S` is its `ThemeState`, with a load command and a save command.
The names must be non-empty and different. It uses Tauri's invoke unless an `Invoke` is supplied.

```ts
import { createTheme } from 'tabler-vue'
import type { ThemeState } from 'tabler-vue'
import { tauriThemeStorage } from 'awna-app-ui'

const theme = createTheme({ storage: tauriThemeStorage<ThemeState>({ load: 'load_theme', save: 'save_theme' }) })
await theme.start()
theme.update({ mode: 'dark' })
// On app teardown: theme.stop()
```

Load returns the saved `ThemeState` or null. Save sends `{ theme: state }` and resolves to undefined.
Storage does not validate loaded state: tabler-vue's controller validates it. The package imports
nothing from tabler-vue at runtime or in types; the consumer's typecheck proves the structural match.

## Title bar

`TitleBar` renders a deep Tauri drag region with a default slot. Its defaults are a `header`,
`2.5rem` height and `6.5rem` start inset, leaving space for macOS window buttons under an overlay
title bar. It applies no platform check. Allowed tags are `header`, `div`, `nav` and `section`; all
others fall back to `header`. `dragRegion` exports the same readonly deep drag attribute for other elements.

```ts
import { h } from 'vue'
import { TitleBar, dragRegion } from 'awna-app-ui'

const bar = h(TitleBar, { height: '3rem', inset: '1rem', tag: 'header' }, () => 'Example')
const other = h('div', { ...dragRegion }, 'Drag here')
```

## Development

```sh
pnpm -C ui typecheck
pnpm -C ui test --maxWorkers=2
pnpm -C ui build
```

The build emits ESM `.js` and `.d.ts` files in `dist/` using only `tsc`.
