import pluginVue from 'eslint-plugin-vue'
import { defineConfigWithVueTs, vueTsConfigs } from '@vue/eslint-config-typescript'

export default defineConfigWithVueTs(
  { ignores: ['dist/**', 'node_modules/**'] },
  pluginVue.configs['flat/recommended'],
  vueTsConfigs.recommended,
  { rules: { 'vue/no-v-html': 'error', 'vue/multi-word-component-names': 'off', 'vue/max-attributes-per-line': 'off', 'vue/singleline-html-element-content-newline': 'off' } },
  // UI texts belong in src/locales. Only templates are checked; only names, units and punctuation are fine there.
  {
    files: ['src/**/*.vue'],
    ignores: ['src/plugins/**'],
    rules: {
      'vue/no-bare-strings-in-template': ['error', {
        allowlist: ['powerCon', 'kWh', 'ct/kWh', '€', '1.8.1', '1.8.2', '·', '*', ':', ',', '.', '/', '(', ')', '-', '–'],
        attributes: {
          '/.+/': ['title', 'aria-label', 'aria-placeholder', 'aria-roledescription', 'aria-valuetext', 'label', 'placeholder', 'alt', 'text', 'subtitle', 'hint', 'prefix', 'suffix', 'close-label', 'action'],
        },
      }],
    },
  },
)
