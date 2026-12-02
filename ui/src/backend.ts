import { inject, provide } from 'vue'
import type { App, InjectionKey } from 'vue'

export interface BackendSlot<B> {
  readonly key: InjectionKey<B>
  provideBackend(backend: B, app?: App): B
  useBackend(): B
}

export function defineBackend<B extends object>(name: string): BackendSlot<B> {
  if (!name) throw new TypeError('A backend name must be non-empty')
  const key: InjectionKey<B> = Symbol(name)
  return {
    key,
    provideBackend(backend, app) {
      if (app) app.provide(key, backend)
      else provide(key, backend)
      return backend
    },
    useBackend() {
      const backend = inject(key, null)
      if (backend == null) throw new Error(`${name}: no backend was provided`)
      return backend
    },
  }
}
