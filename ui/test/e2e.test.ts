import { afterEach, describe, expect, it, vi } from 'vitest'
import { withE2eMocks } from '../src/e2e.js'
import type { MockTable } from '../src/e2e.js'
import type { Invoke } from '../src/invoke.js'

afterEach(() => vi.unstubAllGlobals())

describe('end-to-end mocks', () => {
  it('reads a fresh table on every call and awaits mock results', async () => {
    const invoke = vi.fn<Invoke>().mockResolvedValue('real')
    const args = { value: 1 }
    const mock = vi.fn(async (value: unknown) => value)
    let table: MockTable | undefined = { ping: mock }
    const mustMock = vi.fn(() => true)
    const call = withE2eMocks(invoke as Invoke, { mustMock, table: () => table })
    expect(await call('ping', args)).toBe(args)
    expect(mock).toHaveBeenCalledExactlyOnceWith(args)
    expect(invoke).not.toHaveBeenCalled()
    expect(mustMock).not.toHaveBeenCalled()
    table = undefined
    await expect(call('ping', args)).rejects.toThrow('e2e build: ping has no mock and must not reach the real command')
    expect(mustMock).toHaveBeenCalledWith('ping', args)
    expect(invoke).not.toHaveBeenCalled()
  })

  it('reads the default global anew and propagates mock rejections unchanged', async () => {
    const invoke = vi.fn<Invoke>()
    const call = withE2eMocks(invoke as Invoke, { mustMock: () => true })
    vi.stubGlobal('__wdio_mocks__', { ping: () => 'first' })
    expect(await call('ping')).toBe('first')
    const reason = { failed: true }
    vi.stubGlobal('__wdio_mocks__', { ping: () => Promise.reject(reason) })
    await expect(call('ping')).rejects.toBe(reason)
    expect(invoke).not.toHaveBeenCalled()
  })

  it('ignores inherited and nonfunction entries, and fails closed when required', async () => {
    const invoke = vi.fn<Invoke>()
    const table = Object.assign(Object.create({ ping: () => 'inherited' }), { load_settings: undefined }) as MockTable
    const call = withE2eMocks(invoke as Invoke, { table: () => table, mustMock: () => true })
    for (const command of ['ping', '__proto__', 'constructor', 'toString', 'load_settings']) {
      await expect(call(command)).rejects.toThrow(`e2e build: ${command} has no mock and must not reach the real command`)
    }
    expect(invoke).not.toHaveBeenCalled()
    const own = Object.create(null) as MockTable
    own['__proto__'] = () => 'own'
    expect(await withE2eMocks(invoke as Invoke, { table: () => own, mustMock: () => true })('__proto__')).toBe('own')
  })

  it('forwards unmocked safe calls and preserves real failures', async () => {
    const result = { ok: true }
    const invoke = vi.fn<Invoke>().mockResolvedValue(result)
    const args = { value: 1 }
    const options = { headers: { example: 'value' } }
    const mustMock = vi.fn(() => false)
    const call = withE2eMocks(invoke as Invoke, { table: () => undefined, mustMock })
    expect(await call('ping', args, options)).toBe(result)
    expect(invoke).toHaveBeenCalledExactlyOnceWith('ping', args, options)
    expect(mustMock).toHaveBeenCalledWith('ping', args)
    invoke.mockRejectedValueOnce('failed')
    await expect(call('ping')).rejects.toBe('failed')
  })
})
