import { afterEach, describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import App from './App.vue'
import i18n, { type Locale } from './i18n'
import vuetify from './plugins/vuetify'

afterEach(clearMocks)

describe('App', () => {
  it.each<[Locale, string]>([['de', 'Noch kein Stromkreis angelegt'], ['en', 'No circuit created yet']])('shows the empty window in %s with the version of the core', async (locale, text) => {
    mockIPC((cmd, args) => (cmd === 'run' && (args as { id: string }).id === 'app.version' ? '1.2.3' : null))
    i18n.global.locale.value = locale
    const w = mount(App, { global: { plugins: [i18n, vuetify] } })
    await flushPromises()
    expect(w.text()).toContain(text)
    expect(w.text()).toContain('Version 1.2.3')
    w.unmount()
  })

  it('shows the error of a failed command', async () => {
    mockIPC(() => { throw new Error('kaputt') })
    i18n.global.locale.value = 'en'
    const w = mount(App, { global: { plugins: [i18n, vuetify] } })
    await flushPromises()
    expect(w.find('[role="alert"]').text()).toContain('kaputt')
    w.unmount()
  })
})
