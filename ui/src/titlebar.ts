import { defineComponent, h } from 'vue'
import type { DefineComponent } from 'vue'

export const dragRegion: { readonly 'data-tauri-drag-region': 'deep' } = { 'data-tauri-drag-region': 'deep' }

export const TitleBar: DefineComponent<{ tag?: string; height?: string; inset?: string }> = defineComponent({
  props: {
    tag: { type: String, default: 'header' },
    height: { type: String, default: '2.5rem' },
    inset: { type: String, default: '6.5rem' },
  },
  setup(props, { slots }) {
    return () => h(['header', 'div', 'nav', 'section'].includes(props.tag ?? 'header') ? (props.tag ?? 'header') : 'header', {
      'data-tauri-drag-region': 'deep',
      class: 'awna-titlebar',
      style: {
        height: props.height,
        paddingInlineStart: props.inset,
        paddingInlineEnd: '1rem',
        userSelect: 'none',
        WebkitUserSelect: 'none',
        display: 'flex',
        alignItems: 'center',
      },
    }, slots.default?.())
  },
})

