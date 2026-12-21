// The state of the window. Everything is read again after each change; the core holds the truth.
import { reactive } from 'vue'
import { appearance, run, toAppError } from './api'
import { setLanguage } from './i18n'
import { applyLook } from './look'
import type { AppError, Circuit, Entry, High, Meter, Price, Settings, SystemLook, TotalYear, Years } from './types'

export type Page = 'circuit' | 'read' | 'all' | 'prices' | 'settings'

export const createStore = () => {
  const s = reactive({
    page: 'circuit' as Page,
    circuits: [] as Circuit[],
    /** The chosen circuit. */
    chosen: null as number | null,
    loaded: false,
    totals: [] as TotalYear[],
    totalsError: null as AppError | null,
    error: null as AppError | null,
    settings: { language: null, accent: null, dark: null, server: null } as Settings,
    settingsError: null as AppError | null,
    system: null as SystemLook | null,
    toast: null as { id: number, text: string } | null,
    /** A stored value that is unusually high. */
    high: null as { circuit: number, high: High } | null,
  })

  async function circuit ({ id, name }: { id: number, name: string }): Promise<Circuit> {
    const { meters } = await run<{ meters: Meter[] }>('circuit.show', { circuit: id })
    const prices = await run<Price[]>('price.list', { circuit: id })
    try {
      const years = await run<Years>('consumption.years', { circuit: id })
      return { id, name, meters, prices, years, entries: await run<Entry[]>('consumption.entries', { circuit: id }), error: null }
    } catch (e) {
      return { id, name, meters, prices, years: { years: [], open_since: null }, entries: [], error: toAppError(e) }
    }
  }

  let loads = 0
  async function load () {
    const own = ++loads
    try {
      const list = await run<{ id: number, name: string }[]>('circuit.list')
      const circuits = await Promise.all(list.map(circuit))
      const totals = await run<TotalYear[]>('consumption.all').then(years => ({ years, error: null }), e => ({ years: [], error: toAppError(e) }))
      if (own !== loads) return // a newer one is on its way
      s.circuits = circuits
      s.totals = totals.years
      s.totalsError = totals.error
      if (!s.circuits.some(c => c.id === s.chosen)) s.chosen = s.circuits[0]?.id ?? null
      s.error = null
    } catch (e) { if (own === loads) s.error = toAppError(e) }
    s.loaded = true
  }

  function toast (text: string) { s.toast = { id: (s.toast?.id ?? 0) + 1, text } }

  /** Runs a command that changes data. Rejects with why it was refused; then nothing has changed. */
  async function change<T = unknown> (id: string, params: unknown): Promise<T> {
    const result = await run<T>(id, params)
    s.high = null
    await load()
    return result
  }

  /** Shown on the page of the circuit until it is closed or something changes. */
  function warn (circuit: number, high: High | null) { if (high) s.high = { circuit, high } }

  function useSettings (settings: Settings) {
    s.settings = settings
    s.settingsError = null
    setLanguage(settings.language)
    applyLook(s.system, settings)
  }
  async function loadSettings () {
    try { useSettings(await run<Settings>('settings.show')) } catch (e) { s.settingsError = toAppError(e) }
  }
  async function changeSettings (params: Partial<Settings>) {
    try { useSettings(await run<Settings>('settings.change', params)) } catch (e) { s.settingsError = toAppError(e) }
  }
  /** Rejects with why the storage was not changed. */
  async function changeStorage (params: unknown) {
    useSettings(await run<Settings>('storage.change', params))
    await load()
  }
  /** The desktop may change its look while the window runs. */
  async function readLook () {
    s.system = await appearance().catch(() => null)
    applyLook(s.system, s.settings)
  }

  function open (page: Page, chosen = s.chosen) { s.page = page; s.chosen = chosen }

  return { s, load, toast, change, warn, loadSettings, changeSettings, changeStorage, readLook, open }
}
export type Store = ReturnType<typeof createStore>
