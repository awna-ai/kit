import type { Invoke } from './invoke.js'

export type MockTable = Record<string, ((args: unknown) => unknown) | undefined>
export interface E2eMockOptions {
  /** Commands that leave the test's sandbox must have a mock. */
  mustMock: (command: string, args: unknown) => boolean
  /** Mocks are read on every call; defaults to globalThis.__wdio_mocks__. */
  table?: () => MockTable | undefined
}

export function withE2eMocks(invoke: Invoke, options: E2eMockOptions): Invoke {
  const readTable = options.table ?? (() => (globalThis as typeof globalThis & { __wdio_mocks__?: MockTable }).__wdio_mocks__)
  return async <T>(command: string, args?: Parameters<Invoke>[1], invokeOptions?: Parameters<Invoke>[2]): Promise<T> => {
    const table = readTable()
    const mock = table && Object.hasOwn(table, command) ? table[command] : undefined
    if (typeof mock === 'function') return await mock(args) as T
    if (options.mustMock(command, args)) {
      throw new Error(`e2e build: ${command} has no mock and must not reach the real command`)
    }
    return invoke<T>(command, args, invokeOptions)
  }
}
