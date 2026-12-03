import { invoke as tauriInvoke } from '@tauri-apps/api/core';
export function tauriThemeStorage(options) {
    if (!options.load || !options.save || options.load === options.save) {
        throw new TypeError('Theme command names must be non-empty and differ');
    }
    const invoke = options.invoke ?? tauriInvoke;
    return {
        // The theme controller validates the saved state; storage preserves it unchanged.
        load: () => invoke(options.load),
        async save(state) {
            await invoke(options.save, { theme: state });
        },
    };
}
