// UI texts. Another language only adds a catalog here (decision D2).
import { createI18n } from 'vue-i18n'
import * as vuetifyTexts from 'vuetify/locale'
import vuetify from './plugins/vuetify'
import de from './locales/de.json'
import en from './locales/en.json'

export const messages = { de, en }
export type Locale = keyof typeof messages

/** The first language of the system that has a catalog, else English. */
export function pickLocale (languages: readonly string[]): Locale {
  const known = languages.map(l => l.toLowerCase().split('-')[0]).find(l => l !== undefined && Object.hasOwn(messages, l))
  return (known as Locale | undefined) ?? 'en'
}

const i18n = createI18n({ legacy: false, locale: 'en' as Locale, fallbackLocale: 'en', messages })
vuetify.locale.messages.value = { de: vuetifyTexts.de, en: vuetifyTexts.en }

/** null: the language of the system. */
export function setLanguage (language: Locale | null) {
  const locale = language ?? pickLocale(navigator.languages)
  i18n.global.locale.value = locale
  vuetify.locale.current.value = locale
  document.documentElement.lang = locale
}
setLanguage(null)

export default i18n
