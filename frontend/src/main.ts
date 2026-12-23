import { createApp } from 'vue'
import i18n from './i18n'
import vuetify from './plugins/vuetify'
import App from './App.vue'

// In a browser (Vite dev server) the commands answer with made-up data; the build does not contain it.
async function boot () {
  if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) {
    const { installMock } = await import('./mock')
    // `?update=installs`, `fails` or `blocked` shows the update in the app.
    installMock(undefined, undefined, new URLSearchParams(location.search).get('update') as 'installs' | 'fails' | 'blocked' | null)
  }
  createApp(App).use(i18n).use(vuetify).mount('#app')
}
void boot()
