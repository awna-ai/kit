import { afterEach, describe, expect, it, vi } from 'vitest'
import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import source from '../src/theme.ts?raw'
import backendSource from '../src/backend.ts?raw'
import callSource from '../src/invoke.ts?raw'
import mockSource from '../src/e2e.ts?raw'
import titlebarSource from '../src/titlebar.ts?raw'
import indexSource from '../src/index.ts?raw'
import { tauriThemeStorage } from '../src/theme.js'
import type { Invoke } from '../src/invoke.js'

type ThemeMode = 'light' | 'dark' | 'auto'
interface ThemeState { mode: ThemeMode; primary?: string; base?: string; font?: string; radius?: string }
interface ThemeStorage {
  load(): ThemeState | null | Promise<ThemeState | null>
  save(state: ThemeState): void | Promise<void>
}

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
afterEach(() => { vi.unstubAllGlobals(); vi.clearAllMocks() })

describe('theme storage', () => {
  it('requires distinct non-empty commands', () => {
    for (const options of [{ load: '', save: 'save_theme' }, { load: 'load_settings', save: '' }, { load: 'same', save: 'same' }]) {
      expect(() => tauriThemeStorage(options)).toThrow(TypeError)
    }
  })

  it('loads unchanged, saves the full state, and resolves save to undefined', async () => {
    const state: ThemeState = { mode: 'dark' }
    const invoke = vi.fn<Invoke>().mockResolvedValueOnce(state).mockResolvedValueOnce('ignored').mockResolvedValueOnce(null)
    const storage = tauriThemeStorage({ load: 'load_settings', save: 'save_theme', invoke: invoke as Invoke })
    expect(await storage.load()).toBe(state)
    expect(await storage.save(state)).toBeUndefined()
    expect(await storage.load()).toBeNull()
    expect(invoke.mock.calls).toEqual([['load_settings'], ['save_theme', { theme: state }], ['load_settings']])
    expect(invoke.mock.calls[1]?.[1]).toHaveProperty('theme', state)
  })

  it('uses the default invoke and preserves storage failures', async () => {
    const storage = tauriThemeStorage({ load: 'load_settings', save: 'save_theme' })
    vi.mocked(tauriInvoke).mockResolvedValueOnce(null).mockRejectedValueOnce('failed')
    expect(await storage.load()).toBeNull()
    await expect(storage.save({ mode: 'light' })).rejects.toBe('failed')
    expect(tauriInvoke).toHaveBeenCalledWith('load_settings')
    expect(tauriInvoke).toHaveBeenCalledWith('save_theme', { theme: { mode: 'light' } })
  })

  it('matches the consumer storage contract and round trips through invoke', async () => {
    let saved: ThemeState | null = null
    const invoke: Invoke = async <T>(command: string, args?: Parameters<Invoke>[1]) => {
      if (command === 'save_theme') saved = (args as { theme: ThemeState }).theme
      return (command === 'load_theme' ? saved : undefined) as T
    }
    const storage: ThemeStorage = tauriThemeStorage<ThemeState>({ load: 'load_theme', save: 'save_theme', invoke })
    const state: ThemeState = { mode: 'auto', primary: 'blue', base: 'slate', font: 'sans', radius: 'small' }
    expect(await storage.load()).toBeNull()
    expect(await storage.save(state)).toBeUndefined()
    expect(await storage.load()).toEqual(state)
  })

  it('has no import or export statement mentioning the optional theme peer', () => {
    for (const text of [source, backendSource, callSource, mockSource, titlebarSource, indexSource]) {
      expect(text).not.toMatch(/\b(?:import|export)\b[^;]*?['"]tabler-vue(?:\/[^'"]*)?['"]/)
    }
  })
})
