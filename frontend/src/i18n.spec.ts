import { describe, expect, it } from 'vitest'
import { messages, pickLocale } from './i18n'

const keys = (o: object, at = ''): string[] =>
  Object.entries(o).flatMap(([k, v]) => (typeof v === 'object' && v !== null ? keys(v, at + k + '.') : [at + k])).sort()

describe('catalogs', () => {
  it('have the same keys and no empty text', () => {
    for (const [name, catalog] of Object.entries(messages)) {
      expect(keys(catalog), name).toEqual(keys(messages.en))
      expect(JSON.stringify(catalog), name).not.toContain('""')
    }
  })
})

describe('pickLocale', () => {
  it('takes the first system language with a catalog, else English', () => {
    expect(pickLocale(['de-AT', 'en-US'])).toBe('de')
    expect(pickLocale(['en-GB', 'de'])).toBe('en')
    expect(pickLocale(['fr-FR', 'de-DE'])).toBe('de')
    expect(pickLocale(['fr-FR'])).toBe('en')
    expect(pickLocale(['constructor'])).toBe('en')
    expect(pickLocale([])).toBe('en')
  })
})
