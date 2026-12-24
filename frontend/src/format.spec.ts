import { afterEach, describe, expect, it } from 'vitest'
import { date, dayBefore, errorText, kwh, parseCents, parseDate, parseEuro, parseKwh, reading, toValues } from './format'
import { setLanguage } from './i18n'

afterEach(() => setLanguage('en'))

describe('prices', () => {
  it('reads cents and euros as millionths of a euro', () => {
    setLanguage('de')
    expect([parseCents('32,5'), parseCents('0,0001'), parseEuro('1.000,25')]).toEqual([325_000, 1, 1_000_250_000])
    for (const bad of ['32.5', '1,23456', '-1', '']) expect(parseCents(bad), bad).toBeNull()
  })

  it('ends a period the day before the next one', () => {
    expect([dayBefore('2026-01-01'), dayBefore('2024-03-01')]).toEqual(['2025-12-31', '2024-02-29'])
  })
})

describe('kWh', () => {
  it('reads German and English numbers to the watt-hour', () => {
    setLanguage('de')
    expect(parseKwh('1.234,5')).toBe(1_234_500)
    expect(parseKwh(' 048211,407 ')).toBe(48_211_407)
    expect(parseKwh('0,001')).toBe(1)
    expect(parseKwh('1.234')).toBe(1_234_000)
    for (const bad of ['', '1234.5', '1.5', '1,2345', '-1', '1e3', '1,', ',5', '9'.repeat(30)]) expect(parseKwh(bad), bad).toBeNull()
    setLanguage('en')
    expect(parseKwh('1,234.5')).toBe(1_234_500)
    for (const bad of ['1.234,5', '1234,5', '1.2345']) expect(parseKwh(bad), bad).toBeNull()
  })

  it('shows what it can read again', () => {
    for (const language of ['de', 'en'] as const) {
      setLanguage(language)
      for (const wh of [0, 1, 999, 1_000, 48_211_407, 1_000_000_000_000]) expect(parseKwh(reading(wh))).toBe(wh)
    }
    setLanguage('de')
    expect(kwh(3_650_400)).toBe('3.650,4 kWh')
  })

  it('needs every register', () => {
    expect(toValues('htnt', ['1', '2'])).toEqual({ '1.8.1': 1000, '1.8.2': 2000 })
    expect(toValues('htnt', ['1'])).toBeNull()
  })
})

describe('dates', () => {
  it('are typed day first', () => {
    for (const text of ['1.2.2026', '01/02/2026', '2026-02-01']) expect(parseDate(text)).toBe('2026-02-01')
    for (const bad of ['', '31.2.2026', '29.02.2025', '1.13.2026', '1.2.26', 'heute']) expect(parseDate(bad), bad).toBeNull()
    for (const language of ['de', 'en'] as const) {
      setLanguage(language)
      expect(parseDate(date('2024-02-29'))).toBe('2024-02-29')
    }
  })
})

describe('errors', () => {
  it('are said in the chosen language', () => {
    setLanguage('de')
    const args = { register: '1.8.0', date: '2026-04-01', value: 3_000_500, previous_date: '2026-03-01', previous: 3_110_000 }
    expect(errorText({ code: 'below', args, message: 'raw English' })).toBe('1.8.0: 3.000,5 kWh am 01.04.2026 ist kleiner als 3.110 kWh am 01.03.2026. Zähler gewechselt? Dann den Wechsel eintragen.')
    expect(errorText({ code: 'new_code', args: {}, message: 'boom' })).toBe('Unerwarteter Fehler: boom')
    expect(errorText({ code: 'price_count', args: { max: 1000 }, message: '' })).toBe('Ein Stromkreis hat höchstens 1000 Preiszeiträume.')
    expect(errorText({ code: 'value_range', args: { max: 3000 }, message: '' })).toContain('3 kWh')
  })
})
