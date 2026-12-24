// What the commands answer (crates/engine/src/cmd). Dates are ISO text, values whole watt-hours.
export interface Release { version: string, date: string, running: boolean, sections: { title: string, items: string[] }[] }
export interface UpdateStatus {
  state: 'idle' | 'searching' | 'current' | 'found' | 'installing' | 'installed' | 'failed'
  release: { version: string, page: string, sections: Release['sections'] } | null
  /** Of the download; null while unknown and while the program is swapped. */
  percent: number | null
  /** Why this program cannot install the release. */
  blocked: AppError | null
  /** Why the last install failed. */
  error: AppError | null
}
export type Values = { '1.8.0': number } | { '1.8.1': number, '1.8.2': number }
export type Register = '1.8.0' | '1.8.1' | '1.8.2'
export type HtRegister = '1.8.1' | '1.8.2'
export type Kind = 'normal' | 'htnt'
export interface Reading { id: number, date: string, values: Values }
export interface Meter { id: number, number: string, ht: HtRegister, installed: string, start: Values, removed: { date: string, values: Values } | null, readings: Reading[] }
/** Money in millionths of a euro. */
export interface Cost { normal: number, ht: number, nt: number, base: number, total: number }
export interface Totals {
  first_year: number
  year: number
  normal: number
  ht: number
  nt: number
  total: number
  per_day: number
  /** NT in thousandths of the total. */
  nt_share: number | null
  cost: Cost | null
  cost_per_day: number | null
  price_missing: boolean
  calculated: boolean
  /** Against the year before, in thousandths. */
  change: number | null
  cost_change: number | null
}
export interface Year extends Totals { from: string, to: string, days: number, per_365_days: number | null }
export interface Part { circuit: number, name: string, total: number, share: number | null, cost: number | null, price_missing: boolean }
export interface TotalYear extends Totals { incomplete: boolean, circuits: Part[] }
export type Energy = { normal: number } | { ht: number, nt: number }
export interface Price { id: number, from: string, energy: Energy, base: number }
export interface Years { years: Year[], open_since: string | null }
export interface Entry { kind: 'start' | 'reading' | 'end', meter: number, reading: number | null, date: string, values: Values, used: number | null }
export interface High { per_day: number, usual_per_day: number }
export interface Check { since_last: { from: string, days: number, total: number, per_day: number } | null, unusually_high: High | null }
/** A database server; null port: the usual one. */
export interface Server { kind: 'postgres' | 'mysql', host: string, port: number | null, database: string, user: string, tls: 'verify' | 'unchecked' | 'off' }
/** null server: the local file. */
export interface Settings { language: 'de' | 'en' | null, accent: 'blue' | 'orange' | null, dark: boolean | null, server: Server | null }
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
  prices: Price[]
  /** Why the consumption cannot be calculated. */
  error: AppError | null
  /** Not even the meters can be read: `meters` is empty, but there may be some. */
  unreadable: boolean
}
