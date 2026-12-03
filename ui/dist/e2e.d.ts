import type { Invoke } from './invoke.js';
export type MockTable = Record<string, ((args: unknown) => unknown) | undefined>;
export interface E2eMockOptions {
    /** Commands that leave the test's sandbox must have a mock. */
    mustMock: (command: string, args: unknown) => boolean;
    /** Mocks are read on every call; defaults to globalThis.__wdio_mocks__. */
    table?: () => MockTable | undefined;
}
export declare function withE2eMocks(invoke: Invoke, options: E2eMockOptions): Invoke;
