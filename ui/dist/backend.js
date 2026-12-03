import { inject, provide } from 'vue';
export function defineBackend(name) {
    if (!name)
        throw new TypeError('A backend name must be non-empty');
    const key = Symbol(name);
    return {
        key,
        provideBackend(backend, app) {
            if (app)
                app.provide(key, backend);
            else
                provide(key, backend);
            return backend;
        },
        useBackend() {
            const backend = inject(key, null);
            if (backend == null)
                throw new Error(`${name}: no backend was provided`);
            return backend;
        },
    };
}
