import { describe, expect, it } from 'vitest'
import { createApp, defineComponent, h } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { defineBackend } from '../src/backend.js'

describe('backend slots', () => {
  it('requires a name and makes a fresh, named key each time', () => {
    expect(() => defineBackend('')).toThrow(TypeError)
    const first = defineBackend('example-app')
    expect(first.key.description).toBe('example-app')
    expect(first.key).not.toBe(defineBackend('example-app').key)
  })

  it('provides through an app and resolves in its context without crossing slots', () => {
    const first = defineBackend<{ ping(): string }>('example-app')
    const second = defineBackend<{ ping(): string }>('example-app')
    const app = createApp({})
    const backend = { ping: () => 'ok' }
    expect(first.provideBackend(backend, app)).toBe(backend)
    expect(app.runWithContext(() => first.useBackend())).toBe(backend)
    expect(() => app.runWithContext(() => second.useBackend())).toThrow('example-app: no backend was provided')
    const other = { ping: () => 'other' }
    second.provideBackend(other, app)
    expect(app.runWithContext(() => first.useBackend())).toBe(backend)
    expect(app.runWithContext(() => second.useBackend())).toBe(other)
  })

  it('rejects null and undefined injections', () => {
    const slot = defineBackend<object>('example-app')
    for (const value of [null, undefined]) {
      const app = createApp({})
      app.provide(slot.key, value as unknown as object)
      expect(() => app.runWithContext(() => slot.useBackend())).toThrow('example-app: no backend was provided')
    }
  })

  it('provides in setup and injects into a rendered child', async () => {
    const slot = defineBackend<{ ping(): string }>('example-app')
    const backend = { ping: () => 'ok' }
    const Child = defineComponent({ setup() {
      const provided = slot.useBackend()
      expect(provided).toBe(backend)
      return () => h('span', provided.ping())
    } })
    const Parent = defineComponent({ setup() {
      expect(slot.provideBackend(backend)).toBe(backend)
      return () => h(Child)
    } })
    expect(await renderToString(createApp(Parent))).toBe('<span>ok</span>')
  })
})
