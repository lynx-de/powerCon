// What the commands answer (crates/engine/src/cmd). Dates are ISO text, values whole watt-hours.
export type Values = { '1.8.0': number } | { '1.8.1': number, '1.8.2': number }
export type Register = '1.8.0' | '1.8.1' | '1.8.2'
export type HtRegister = '1.8.1' | '1.8.2'
export type Kind = 'normal' | 'htnt'
export interface Reading { id: number, date: string, values: Values }
export interface Meter { id: number, number: string, ht: HtRegister, installed: string, start: Values, removed: { date: string, values: Values } | null, readings: Reading[] }
export interface Year { first_year: number, year: number, from: string, to: string, days: number, total: number, per_day: number, per_365_days: number | null }
export interface Years { years: Year[], open_since: string | null }
export interface Entry { kind: 'start' | 'reading' | 'end', meter: number, reading: number | null, date: string, values: Values, used: number | null }
export interface High { per_day: number, usual_per_day: number }
export interface Check { since_last: { from: string, days: number, total: number, per_day: number } | null, unusually_high: High | null }
export interface Settings { language: 'de' | 'en' | null, accent: 'blue' | 'orange' | null, dark: boolean | null }
/** `Error::to_json` of the engine; `code` names a text below `errors` in the catalogs. */
export interface AppError { code: string, args: Record<string, string | number>, message: string }
/** What the system decides; null = not readable. */
export interface SystemLook { font: string | null, accent: string | null, dark: boolean | null, css_accent: boolean }

export interface Circuit {
  id: number
  name: string
  meters: Meter[]
  years: Years
  entries: Entry[]
  /** Why the consumption cannot be calculated. */
  error: AppError | null
}
