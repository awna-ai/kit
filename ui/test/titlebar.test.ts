import { describe, expect, it } from 'vitest'
import { h } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { dragRegion, TitleBar } from '../src/titlebar.js'

describe('title bar', () => {
  it('exports the deep drag attribute', () => {
    expect(dragRegion).toEqual({ 'data-tauri-drag-region': 'deep' })
  })

  it('renders the default header, drag region, styles and slot content', async () => {
    const html = await renderToString(h(TitleBar, {}, { default: () => h('span', 'Example') }))
    expect(html).toBe('<header data-tauri-drag-region="deep" class="awna-titlebar" style="height:2.5rem;padding-inline-start:6.5rem;padding-inline-end:1rem;user-select:none;webkit-user-select:none;display:flex;align-items:center;"><span>Example</span></header>')
  })

  it('renders valid custom tags and dimensions with no slot', async () => {
    for (const tag of ['header', 'div', 'nav', 'section']) {
      const html = await renderToString(h(TitleBar, { tag, height: '3rem', inset: '1rem' }))
      expect(html).toBe(`<${tag} data-tauri-drag-region="deep" class="awna-titlebar" style="height:3rem;padding-inline-start:1rem;padding-inline-end:1rem;user-select:none;webkit-user-select:none;display:flex;align-items:center;"></${tag}>`)
    }
  })

  it('falls back to header for every invalid tag', async () => {
    for (const tag of ['', 'Header', '1header', 'header onclick=alert(1)', '<div>', 'a_b', 'example-bar', 'script', 'iframe', 'span']) {
      const html = await renderToString(h(TitleBar, { tag }))
      expect(html.startsWith('<header data-tauri-drag-region="deep"')).toBe(true)
      expect(html.endsWith('</header>')).toBe(true)
    }
  })
})
