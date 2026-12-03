export function withE2eMocks(invoke, options) {
    const readTable = options.table ?? (() => globalThis.__wdio_mocks__);
    return async (command, args, invokeOptions) => {
        const table = readTable();
        const mock = table && Object.hasOwn(table, command) ? table[command] : undefined;
        if (typeof mock === 'function')
            return await mock(args);
        if (options.mustMock(command, args)) {
            throw new Error(`e2e build: ${command} has no mock and must not reach the real command`);
        }
        return invoke(command, args, invokeOptions);
    };
}
