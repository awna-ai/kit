import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import type { Invoke } from './invoke.js'

/** Matches the consumer theme storage contract for S; pass it as createTheme's `storage`. */
export interface CommandThemeStorage<S> {
  load(): Promise<S | null>
  save(state: S): Promise<void>
}

export interface TauriThemeStorageOptions {
  load: string
  save: string
  invoke?: Invoke
}

export function tauriThemeStorage<S = unknown>(options: TauriThemeStorageOptions): CommandThemeStorage<S> {
  if (!options.load || !options.save || options.load === options.save) {
    throw new TypeError('Theme command names must be non-empty and differ')
  }
  const invoke = options.invoke ?? tauriInvoke
  return {
    // The theme controller validates the saved state; storage preserves it unchanged.
    load: () => invoke<S | null>(options.load),
    async save(state) {
      await invoke<void>(options.save, { theme: state })
    },
  }
}
