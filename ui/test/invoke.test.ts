import { afterEach, describe, expect, it, vi } from 'vitest'
import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import { ApiError, createCall, isApiErrorPayload } from '../src/invoke.js'
import type { Invoke } from '../src/invoke.js'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
afterEach(() => { vi.unstubAllGlobals(); vi.clearAllMocks() })

describe('command calls', () => {
  it('accepts only own status and message with the exact payload shape', () => {
    for (const status of [100, 200, 599]) {
      for (const message of [null, '', 'failed']) expect(isApiErrorPayload({ status, message })).toBe(true)
    }
    for (const value of [null, undefined, [], 'failed', 200, {},
      { status: 99, message: null }, { status: 600, message: null },
      { status: 200.5, message: null }, { status: NaN, message: null },
      { status: Infinity, message: null }, { status: '200', message: null },
      { status: 200 }, { status: 200, message: undefined }, { status: 200, message: 1 },
      Object.create({ status: 200, message: null }),
      Object.assign(Object.create({ message: null }), { status: 200 }),
      Object.assign(Object.create({ status: 200 }), { message: null }),
      Object.assign([], { status: 200, message: null })]) expect(isApiErrorPayload(value)).toBe(false)
  })

  it('builds an Error with status, command and optional server message', () => {
    const error = new ApiError(409, 'ping', 'try again')
    expect(error).toBeInstanceOf(ApiError)
    expect(error).toBeInstanceOf(Error)
    expect(error).toMatchObject({ name: 'ApiError', status: 409, command: 'ping', serverMessage: 'try again', message: 'ping failed (409): try again' })
    expect(new ApiError(500, 'ping')).toMatchObject({ message: 'ping failed (500)', serverMessage: undefined })
    expect(new ApiError(500, 'ping', '').message).toBe('ping failed (500)')
  })

  it('forwards all arguments and returns the exact result, including the default invoke', async () => {
    const result = { ok: true }
    const invoke = vi.fn<Invoke>().mockResolvedValue(result)
    const args = { value: 1 }
    const options = { headers: { example: 'value' } }
    expect(await createCall({ invoke: invoke as Invoke })('ping', args, options)).toBe(result)
    expect(invoke).toHaveBeenCalledExactlyOnceWith('ping', args, options)
    vi.mocked(tauriInvoke).mockResolvedValue(result)
    expect(await createCall()('ping')).toBe(result)
    expect(tauriInvoke).toHaveBeenCalledExactlyOnceWith('ping', undefined, undefined)
  })

  it('maps valid rejections and preserves every other rejected value without retry', async () => {
    const invoke = vi.fn<Invoke>()
    const call = createCall({ invoke: invoke as Invoke })
    for (const message of [null, 'failed']) {
      invoke.mockRejectedValueOnce({ status: 403, message })
      await expect(call('ping')).rejects.toMatchObject({ name: 'ApiError', status: 403, command: 'ping', serverMessage: message ?? undefined })
    }
    for (const reason of ['failed', null, undefined, new Error('failed'), { status: 99, message: null }]) {
      invoke.mockRejectedValueOnce(reason)
      await expect(call('ping')).rejects.toBe(reason)
    }
    expect(invoke).toHaveBeenCalledTimes(7)
  })

  it('emits matching local ids before invocation and after success or failure', async () => {
    const seen: Array<[string, number]> = []
    vi.stubGlobal('CustomEvent', class { constructor(readonly type: string, readonly init: { detail: { id: number } }) {} get detail() { return this.init.detail } })
    vi.stubGlobal('dispatchEvent', (event: CustomEvent<{ id: number }>) => {
      expect(event).toBeInstanceOf(CustomEvent)
      seen.push([event.type, event.detail.id])
      return true
    })
    const invoke = vi.fn<Invoke>().mockImplementation(async () => {
      expect(seen.at(-1)?.[0]).toBe('call')
      return 'ok'
    })
    const call = createCall({ invoke: invoke as Invoke, events: { call: 'call', settled: 'settled' } })
    await call('ping')
    invoke.mockRejectedValueOnce('failed')
    await expect(call('ping')).rejects.toBe('failed')
    await createCall({ invoke: invoke as Invoke, events: { call: 'call', settled: 'settled' } })('ping')
    expect(seen).toEqual([['call', 1], ['settled', 1], ['call', 2], ['settled', 2], ['call', 1], ['settled', 1]])
  })

  it('dispatches nothing without events or a callable dispatchEvent', async () => {
    const dispatch = vi.fn()
    vi.stubGlobal('dispatchEvent', dispatch)
    await createCall({ invoke: vi.fn<Invoke>().mockResolvedValue('ok') as Invoke })('ping')
    expect(dispatch).not.toHaveBeenCalled()
    vi.stubGlobal('dispatchEvent', undefined)
    vi.stubGlobal('CustomEvent', undefined)
    await expect(createCall({ invoke: vi.fn<Invoke>().mockResolvedValue('ok') as Invoke, events: { call: 'call', settled: 'settled' } })('ping')).resolves.toBe('ok')
  })

  it('refuses empty or identical event names at creation', () => {
    for (const events of [{ call: '', settled: 'settled' }, { call: 'call', settled: '' }, { call: 'same', settled: 'same' }]) {
      expect(() => createCall({ events })).toThrow(TypeError)
    }
  })
})
