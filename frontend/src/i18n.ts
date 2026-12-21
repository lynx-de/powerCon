// UI texts. Another language only adds a catalog here (decision D2).
import { createI18n } from 'vue-i18n'
import de from './locales/de.json'
import en from './locales/en.json'

export const messages = { de, en }
export type Locale = keyof typeof messages

/** The first language of the system that has a catalog, else English. */
export function pickLocale (languages: readonly string[]): Locale {
  const known = languages.map(l => l.toLowerCase().split('-')[0]).find(l => l !== undefined && Object.hasOwn(messages, l))
  return (known as Locale | undefined) ?? 'en'
}

const locale = pickLocale(navigator.languages)
document.documentElement.lang = locale

export default createI18n({ legacy: false, locale, fallbackLocale: 'en', messages })
