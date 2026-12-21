import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'
import vuetify from 'vite-plugin-vuetify'

export default defineConfig({
  plugins: [
    vue(), vuetify({ autoImport: true }),
    // The dev server has no favicon; an empty one keeps a 404 out of its console.
    { name: 'no-favicon', apply: 'serve', transformIndexHtml: () => [{ tag: 'link', attrs: { rel: 'icon', href: 'data:,' } }] },
  ],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { target: 'safari16', outDir: 'dist', emptyOutDir: true },
  test: { environment: 'jsdom', server: { deps: { inline: ['vuetify'] } } },
})
