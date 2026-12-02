import { expect, it } from 'vitest'
import * as api from '../src/index.js'

it('exports exactly the public runtime API', () => {
  expect(Object.keys(api).sort()).toEqual([
    'ApiError', 'TitleBar', 'createCall', 'defineBackend', 'dragRegion',
    'isApiErrorPayload', 'tauriThemeStorage', 'withE2eMocks',
  ].sort())
})
