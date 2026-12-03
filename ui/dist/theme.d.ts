import type { Invoke } from './invoke.js';
/** Matches the consumer theme storage contract for S; pass it as createTheme's `storage`. */
export interface CommandThemeStorage<S> {
    load(): Promise<S | null>;
    save(state: S): Promise<void>;
}
export interface TauriThemeStorageOptions {
    load: string;
    save: string;
    invoke?: Invoke;
}
export declare function tauriThemeStorage<S = unknown>(options: TauriThemeStorageOptions): CommandThemeStorage<S>;
