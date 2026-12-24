// Numbers, dates and errors as text in the chosen language, and back. Watt-hours stay whole numbers;
// only the text shown is divided.
import i18n from './i18n'
import type { AppError, High, HtRegister, Kind, Meter, Register, Values } from './types'

const { t } = i18n.global
const isGerman = () => i18n.global.locale.value === 'de'
const tag = () => (isGerman() ? 'de-DE' : 'en-GB')

/** Counter value: up to the watt-hour. */
export const reading = (wh: number) => (wh / 1000).toLocaleString(tag(), { minimumFractionDigits: 1, maximumFractionDigits: 3 })
export const kwh = (wh: number, digits = 1) => `${(wh / 1000).toLocaleString(tag(), { maximumFractionDigits: digits })} kWh`

/** A typed number with up to `digits` decimals as a whole number of 10^-digits; null when it is not one. Never through a fraction. */
export function parseFixed (text: string, digits: number): number | null {
  const [group, point] = isGerman() ? ['\\.', ','] : [',', '\\.']
  const m = new RegExp(`^(\\d{1,3}(?:${group}\\d{3})+|\\d+)(?:${point}(\\d{1,${digits}}))?$`).exec(text.trim())
  if (!m?.[1]) return null
  const whole = Number(m[1].replace(/\D/g, '')) * 10 ** digits + Number((m[2] ?? '').padEnd(digits, '0'))
  return Number.isSafeInteger(whole) ? whole : null
}
/** Whole watt-hours of a typed number of kWh. */
export const parseKwh = (text: string) => parseFixed(text, 3)
/** Millionths of a euro of a typed number of cents, and of euros. */
export const parseCents = (text: string) => parseFixed(text, 4)
export const parseEuro = (text: string) => parseFixed(text, 6)

export const euro = (micro: number) => (micro / 1e6).toLocaleString(tag(), { style: 'currency', currency: 'EUR' })
/** A price per kWh in cents, and a base price in euros, both as they are typed. */
export const cents = (micro: number) => (micro / 1e4).toLocaleString(tag(), { minimumFractionDigits: 2, maximumFractionDigits: 4 })
export const euros = (micro: number) => (micro / 1e6).toLocaleString(tag(), { minimumFractionDigits: 2, maximumFractionDigits: 6 })
/** Thousandths as percent. */
export const percent = (permille: number) => (permille / 1000).toLocaleString(tag(), { style: 'percent', maximumFractionDigits: 1 })
export const change = (permille: number) => (permille / 1000).toLocaleString(tag(), { style: 'percent', maximumFractionDigits: 1, signDisplay: 'exceptZero' })
export const yearName = (y: { first_year: number, year: number }) => (y.first_year === y.year ? String(y.year) : `${y.first_year}–${y.year}`)
/** The day before an ISO date: where a period ends when the next one starts. */
export function dayBefore (day: string): string {
  const [y = 0, m = 1, d = 1] = day.split('-').map(Number)
  return isoDate(new Date(y, m - 1, d - 1))
}

const iso = (y: number, m: number, d: number) => [String(y).padStart(4, '0'), String(m).padStart(2, '0'), String(d).padStart(2, '0')].join('-')
export const isoDate = (d: Date) => iso(d.getFullYear(), d.getMonth() + 1, d.getDate())
export const today = () => isoDate(new Date())

/** Day, month and year as they are typed. */
export function date (day: string): string {
  const [y, m, d] = day.split('-')
  return isGerman() ? `${d}.${m}.${y}` : `${d}/${m}/${y}`
}
export const period = (from: string, to: string) => t('meter.fromTo', { from: date(from), to: date(to) })

/** The ISO text of a typed date, day first; null when there is no such day. */
export function parseDate (text: string): string | null {
  const s = text.trim()
  const typed = /^(\d{1,2})[./](\d{1,2})[./](\d{4})$/.exec(s)
  const given = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s)
  const [y, m, d] = typed ? [Number(typed[3]), Number(typed[2]), Number(typed[1])] : given ? [Number(given[1]), Number(given[2]), Number(given[3])] : [0, 0, 0]
  if (y < 1000) return null
  const real = new Date(y, m - 1, d)
  return real.getMonth() === m - 1 && real.getDate() === d ? iso(y, m, d) : null
}

export function errorText (e: AppError): string {
  const args: Record<string, string | number> = { ...e.args, message: e.message }
  for (const k of ['date', 'previous_date']) if (k in args) args[k] = date(String(args[k]))
  for (const k of ['value', 'previous', 'max']) {
    // `max` is a number of price periods there.
    if (k in args && e.code !== 'price_count') args[k] = kwh(Number(args[k]), 3)
  }
  const text = t(i18n.global.te(`errors.${e.code}`) ? `errors.${e.code}` : 'errors.internal', args)
  return args.circuit === undefined ? text : `${args.circuit}: ${text}`
}
export const highText = (h: High) => t('high', { perDay: kwh(h.per_day), usual: kwh(h.usual_per_day) })

export const kindOf = (v: Values): Kind => ('1.8.0' in v ? 'normal' : 'htnt')
export const registers = (kind: Kind): Register[] => (kind === 'normal' ? ['1.8.0'] : ['1.8.1', '1.8.2'])
/** The register as printed on the meter, with what it counts. */
export const registerName = (r: Register, ht: HtRegister) => (r === '1.8.0' ? r : `${r} ${r === ht ? 'HT' : 'NT'}`)
export const valueOf = (v: Values, r: Register) => (v as Partial<Record<Register, number>>)[r]
/** One text per register, for the input fields. */
export const texts = (v: Values) => registers(kindOf(v)).map(r => reading(valueOf(v, r) ?? 0))
/** null when a text is not a number of kWh. */
export function toValues (kind: Kind, typed: string[]): Values | null {
  const wh = registers(kind).map((r, i) => [r, parseKwh(typed[i] ?? '')] as const)
  return wh.every(([, v]) => v !== null) ? Object.fromEntries(wh) as Values : null
}
/** The newest value of a meter in use. */
export const last = (m: Meter) => m.readings.at(-1) ?? { date: m.installed, values: m.start }
