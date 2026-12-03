import type { App, InjectionKey } from 'vue';
export interface BackendSlot<B> {
    readonly key: InjectionKey<B>;
    provideBackend(backend: B, app?: App): B;
    useBackend(): B;
}
export declare function defineBackend<B extends object>(name: string): BackendSlot<B>;
