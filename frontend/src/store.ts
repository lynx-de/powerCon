// The state of the window. Everything is read again after each change; the core holds the truth.
import { reactive } from 'vue'
import { appearance, run, toAppError } from './api'
import { setLanguage } from './i18n'
import { applyLook } from './look'
import type { AppError, Circuit, Entry, High, Meter, Price, Release, Server, Settings, SystemLook, TotalYear, Years } from './types'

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
    /** Why `config.json` cannot be read; it can be replaced. */
    broken: null as AppError | null,
    system: null as SystemLook | null,
    /** Every released version with what it brought, newest first. */
    releases: [] as Release[],
    /** A new storage is connecting; until then everything goes to the old one. */
    switching: null as { server: Server | null } | null,
    /** Why the last change of the storage failed, and where it was to go. Never the password. */
    storageFailure: null as { server: Server | null, error: AppError } | null,
    /** How often another storage took the place; what a page keeps of the old one goes with it. */
    generation: 0,
    /** Readings are being saved one by one; the storage must not change in between. */
    saving: false,
    toast: null as { id: number, text: string } | null,
    /** A stored value that is unusually high. */
    high: null as { circuit: number, high: High } | null,
  })

  async function circuit ({ id, name }: { id: number, name: string }): Promise<Circuit> {
    const { meters } = await run<{ meters: Meter[] }>('circuit.show', { circuit: id })
    let prices: Price[] = []
    try {
      prices = await run<Price[]>('price.list', { circuit: id })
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
    } catch (e) {
      if (own !== loads) return
      s.error = toAppError(e)
    }
    s.loaded = true
  }

  function toast (text: string) { s.toast = { id: (s.toast?.id ?? 0) + 1, text } }

  /** Runs a command that changes data. Rejects with why it was refused; then nothing has changed, or it is not known. */
  async function change<T = unknown> (id: string, params: unknown): Promise<T> {
    const result = await run<T>(id, params).catch(async (e: unknown) => {
      if (toAppError(e).code === 'unconfirmed') await load() // shows whether it is there
      throw e
    })
    s.high = null
    await load()
    return result
  }

  /** Shown on the page of the circuit until it is closed or something changes. */
  function warn (circuit: number, high: High | null) { if (high) s.high = { circuit, high } }

  function useSettings (settings: Settings) {
    s.settings = settings
    s.settingsError = null
    s.broken = null
    setLanguage(settings.language)
    applyLook(s.system, settings)
  }
  async function loadSettings () {
    try { useSettings(await run<Settings>('settings.show')) } catch (e) {
      const error = toAppError(e)
      if (error.code === 'config') s.broken = error
      else s.settingsError = error
    }
  }
  /** Its ids mean something else in the new storage, so nobody may click on it any more. */
  function forgetData () { Object.assign(s, { circuits: [], totals: [], loaded: false, high: null, generation: s.generation + 1 }) }
  async function resetSettings () {
    if (s.saving || s.switching) return
    s.switching = { server: null }
    try {
      useSettings(await run<Settings>('settings.reset'))
    } catch (e) {
      s.broken = toAppError(e)
      return
    } finally { s.switching = null }
    forgetData()
    await load()
  }
  async function changeSettings (params: Partial<Settings>) {
    try { useSettings(await run<Settings>('settings.change', params)) } catch (e) { s.settingsError = toAppError(e) }
  }
  /** Whether the storage was changed; why not is in `storageFailure`, also when the settings were left meanwhile. */
  async function changeStorage (params: { server: Server | null, password?: string }) {
    if (s.saving || s.switching) return false
    s.switching = { server: params.server }
    s.storageFailure = null
    try {
      useSettings(await run<Settings>('storage.change', params))
    } catch (e) {
      s.storageFailure = { server: params.server, error: toAppError(e) }
      return false
    } finally { s.switching = null }
    forgetData()
    await load()
    return true
  }
  /** Needs no database, so it also works when the data cannot be read. */
  async function loadReleases () { s.releases = await run<Release[] | null>('app.releaseNotes').catch(() => null) ?? [] }
  /** The desktop may change its look while the window runs. */
  async function readLook () {
    s.system = await appearance().catch(() => null)
    applyLook(s.system, s.settings)
  }

  function open (page: Page, chosen = s.chosen) {
    // A failed change was seen in the settings; one that fails after leaving them is set later and still shows.
    if (s.page === 'settings' && page !== 'settings') s.storageFailure = null
    s.page = page
    s.chosen = chosen
  }

  return { s, load, toast, change, warn, loadSettings, resetSettings, changeSettings, changeStorage, loadReleases, readLook, open }
}
export type Store = ReturnType<typeof createStore>
