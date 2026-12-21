import { createApp } from 'vue'
import i18n from './i18n'
import vuetify from './plugins/vuetify'
import App from './App.vue'

// In a browser (Vite dev server) the commands answer with made-up data; the build does not contain it.
async function boot () {
  if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) (await import('./mock')).installMock()
  createApp(App).use(i18n).use(vuetify).mount('#app')
}
void boot()
