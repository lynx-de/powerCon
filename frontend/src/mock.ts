// Made-up answers for the Vite dev server, browser checks and tests (no Tauri); nothing here is used inside the app.
// Keeps its data in memory and calculates just enough for the window: the rules are in crates/model.
import { mockIPC } from '@tauri-apps/api/mocks'
import type { Cost, Entry, Meter, Price, Register, Settings, SystemLook, TotalYear, UpdateStatus, Values, Year } from './types'

const wh = (v: Values) => Object.values(v).reduce((a: number, b: number) => a + b, 0)
const days = (from: string, to: string) => Math.max(1, Math.round((Date.parse(to) - Date.parse(from)) / 86_400_000))
const refuse = (code: string, args: object = {}) => { throw { code, args, message: code } }

type Stored = { id: number, name: string, meters: Meter[], prices?: Price[] }
export function sample (): Stored[] {
  const one = (n: number): Values => ({ '1.8.0': n })
  const two = (a: number, b: number): Values => ({ '1.8.1': a, '1.8.2': b })
  return [
    { id: 1, name: 'Haushalt', meters: [
      { id: 1, number: 'EMH 4821 7730', ht: '1.8.1', installed: '2023-12-31', start: two(41_000_000, 32_000_000), removed: { date: '2025-05-19', values: two(44_211_400, 34_120_800) }, readings: [{ id: 1, date: '2024-12-30', values: two(43_300_000, 33_400_000) }] },
      { id: 2, number: 'LOG 6605 1182', ht: '1.8.1', installed: '2025-05-19', start: two(0, 0), removed: null, readings: [{ id: 2, date: '2025-12-31', values: two(1_500_000, 900_000) }] },
    ], prices: [{ id: 1, from: '2023-12-31', energy: { normal: 320_000 }, base: 12_000_000 }] },
    { id: 2, name: 'Wallbox', meters: [
      { id: 3, number: 'ISK 3302 9518', ht: '1.8.1', installed: '2024-01-11', start: one(1_986_200), removed: null, readings: [{ id: 3, date: '2024-12-28', values: one(3_300_000) }, { id: 4, date: '2025-12-29', values: one(4_900_500) }] },
    ] },
  ]
}

const entries = (meters: Meter[]): Entry[] => meters.flatMap(m => {
  const points: Omit<Entry, 'used'>[] = [
    { kind: 'start', meter: m.id, reading: null, date: m.installed, values: m.start },
    ...m.readings.map(r => ({ kind: 'reading' as const, meter: m.id, reading: r.id, date: r.date, values: r.values })),
    ...(m.removed ? [{ kind: 'end' as const, meter: m.id, reading: null, ...m.removed }] : []),
  ]
  return points.map((p, i) => ({ ...p, used: i ? wh(p.values) - wh(points[i - 1]!.values) : null }))
})
/** Thousandths against the value before; null without one. */
const delta = (now: number | null, before: number | null | undefined) => (now === null || !before ? null : Math.round((now - before) * 1000 / before))
/** Simplified: every reading in December is an annual one, and the price valid on it counts for the whole year. */
function years ({ meters, prices = [] }: Stored) {
  const all = entries(meters)
  let from = all[0]?.date ?? ''
  let total = 0
  let nt = 0
  const out: Year[] = []
  for (const e of all) {
    total += e.used ?? 0
    const before = all[all.indexOf(e) - 1]
    if (e.used !== null && before && '1.8.2' in e.values && '1.8.2' in before.values) nt += e.values['1.8.2'] - before.values['1.8.2']
    if (e.date.slice(5, 7) !== '12' || e.date === from) continue
    const n = days(from, e.date)
    const year = Number(e.date.slice(0, 4))
    const p = prices.filter(p => p.from <= e.date).at(-1)
    let cost: Cost | null = null
    if (p) {
      const energy = Math.round(total * ('normal' in p.energy ? p.energy.normal : p.energy.ht) / 1000)
      cost = { normal: energy, ht: 0, nt: 0, base: 12 * p.base, total: energy + 12 * p.base }
    }
    const before_year = n < 304 || out.at(-1)?.per_365_days == null ? undefined : out.at(-1)
    const per_day = Math.round(total / n)
    const cost_per_day = cost && Math.round(cost.total / n)
    out.push({
      first_year: year, year, from, to: e.date, days: n, normal: nt ? 0 : total, ht: nt ? total - nt : 0, nt, total, per_day, per_365_days: n < 304 ? null : Math.round(total * 365 / n),
      nt_share: nt ? Math.round(nt * 1000 / total) : null, cost, cost_per_day, price_missing: !p, calculated: prices.some(p => p.from > from && p.from < e.date),
      change: delta(per_day, before_year?.per_day), cost_change: p && !before_year?.price_missing ? delta(cost_per_day, before_year?.cost_per_day) : null,
    })
    from = e.date
    total = 0
    nt = 0
  }
  return { years: out, open_since: meters.some(m => !m.removed) ? from : null }
}
function totals (circuits: Stored[]): TotalYear[] {
  const all = circuits.flatMap(c => years(c).years.map(y => ({ c, y })))
  const out: TotalYear[] = []
  for (const year of [...new Set(all.map(a => a.y.year))].sort((a, b) => a - b)) {
    const members = all.filter(a => a.y.year === year)
    const sum = (f: (y: Year) => number) => members.reduce((n, a) => n + f(a.y), 0)
    const total = sum(y => y.total)
    const cost = members.some(a => a.y.cost) ? { normal: sum(y => y.cost?.normal ?? 0), ht: 0, nt: 0, base: sum(y => y.cost?.base ?? 0), total: sum(y => y.cost?.total ?? 0) } : null
    const [ht, nt] = [sum(y => y.ht), sum(y => y.nt)]
    const per_day = sum(y => y.per_day)
    const cost_per_day = cost && sum(y => y.cost_per_day ?? 0)
    const price_missing = members.some(a => a.y.price_missing)
    const before = out.at(-1)
    const same = before?.year === year - 1 && !before.incomplete && before.circuits.map(c => c.circuit).join() === members.map(a => a.c.id).join() && members.every(a => a.y.per_365_days !== null)
    out.push({
      first_year: year, year, total, normal: sum(y => y.normal), ht, nt, nt_share: nt ? Math.round(nt * 1000 / (ht + nt)) : null, per_day,
      cost, cost_per_day, price_missing, calculated: members.some(a => a.y.calculated), incomplete: members.some(a => a.y.per_365_days === null),
      change: same ? delta(per_day, before.per_day) : null, cost_change: same && !price_missing && !before.price_missing ? delta(cost_per_day, before.cost_per_day) : null,
      circuits: members.map(({ c, y }) => ({ circuit: c.id, name: c.name, total: y.total, share: Math.round(y.total * 1000 / total), cost: y.cost?.total ?? null, price_missing: y.price_missing })),
    })
  }
  return out
}
function check (meters: Meter[]) {
  if (meters.filter(m => !m.removed).length > 1) refuse('overlap', { a: meters[0]!.number, b: meters[1]!.number })
  for (const m of meters) {
    m.readings.sort((a, b) => a.date.localeCompare(b.date))
    const all = entries([m])
    all.forEach((e, i) => {
      const before = all[i - 1]
      if (!before) return
      if (e.date < before.date) refuse('outside_meter', { date: e.date, number: m.number })
      if (e.date === before.date && e.kind === before.kind) refuse('same_day', { date: e.date, number: m.number })
      for (const [r, v] of Object.entries(e.values)) {
        const previous = (before.values as Record<string, number>)[r as Register]
        if (previous === undefined) refuse('kind', { date: e.date, number: m.number })
        else if (v < previous) refuse('below', { register: r, date: e.date, value: v, previous_date: before.date, previous })
      }
    })
  }
}

/** What a search finds: nothing, a release that installs, one that fails to, or one this program cannot install. */
export type Newer = null | 'installs' | 'fails' | 'blocked'

/* eslint-disable @typescript-eslint/no-explicit-any -- the params of every command */
export function installMock (circuits: Stored[] = sample(), look: SystemLook | null = { font: null, accent: null, dark: null, css_accent: false }, newer: Newer = null) {
  let next = 100
  let settings: Settings = { language: null, accent: null, dark: null, server: null }
  const update: UpdateStatus = { state: 'idle', release: null, percent: null, blocked: null, error: null }
  const error = (code: string) => ({ code, args: {}, message: code })
  const circuit = (id: number) => circuits.find(c => c.id === id) ?? refuse('not_found') as never
  const ofMeter = (id: number) => circuits.find(c => c.meters.some(m => m.id === id)) ?? refuse('not_found') as never
  const ofReading = (id: number) => circuits.flatMap(c => c.meters).find(m => m.readings.some(r => r.id === id)) ?? refuse('not_found') as never
  /** Changes a copy; it counts when it passes the check. */
  const change = (c: Stored, edit: (meters: Meter[]) => void, dry = false) => {
    const meters = structuredClone(JSON.parse(JSON.stringify(c.meters)) as Meter[])
    edit(meters)
    check(meters)
    meters.sort((a, b) => a.installed.localeCompare(b.installed))
    if (!dry) c.meters = meters
    return meters
  }
  const since = (meters: Meter[], meter: number, date: string) => {
    const all = entries(meters.filter(m => m.id === meter))
    const at = all.findIndex(e => e.date === date && e.kind !== 'start')
    const [e, from] = [all[at], all[at - 1]]
    if (!e || !from) return { since_last: null, unusually_high: null }
    const n = days(from.date, date)
    const per_day = Math.round((e.used ?? 0) / n)
    return { since_last: { from: from.date, days: n, total: e.used, per_day }, unusually_high: per_day > 40_000 ? { per_day, usual_per_day: 6_000 } : null }
  }
  const freeName = (typed: string) => {
    const name = typed.trim()
    if (circuits.some(c => c.name === name)) refuse('name_taken', { name })
    return name
  }
  const ofPrice = (id: number) => circuits.find(c => c.prices?.some(p => p.id === id)) ?? refuse('not_found') as never
  const setPrice = (c: Stored, price: Price) => {
    const others = (c.prices ?? []).filter(p => p.id !== price.id)
    if (others.some(p => p.from === price.from)) refuse('price_day', { date: price.from })
    c.prices = [...others, price].sort((a, b) => a.from.localeCompare(b.from))
  }
  const add = (p: any, id: number) => (ms: Meter[]) => { ms.find(m => m.id === p.meter)?.readings.push({ id, date: p.date, values: p.values }) }
  const commands: Record<string, (p: any) => unknown> = {
    'app.version': () => '0.0.0',
    'app.releaseNotes': () => [
      { version: '26.53.01', date: '2026-12-28', running: true, sections: [{ title: 'Fixed', items: ['**Menu:** `run <id> -` stays text, <b>also this</b>.', ...Array.from({ length: 24 }, (_, i) => `Made-up note ${i + 1}, long enough that the dialog has to scroll in a small window.`)] }] },
      { version: '26.52.01', date: '2026-12-21', running: false, sections: [{ title: 'New', items: ['The first release.'] }] },
    ],
    'app.checkUpdate': () => {
      if (!newer) return Object.assign(update, { state: 'current' })
      const release = { version: '27.02.01', page: 'https://github.com/lynx-de/powerCon/releases/tag/27.02.01', sections: [{ title: 'New', items: ['Something <b>new</b>.'] }] }
      return Object.assign(update, { state: 'found', release, blocked: newer === 'blocked' ? error('update_readonly') : null })
    },
    'app.installUpdate': () => new Promise(resolve => {
      Object.assign(update, { state: 'installing', percent: 0, error: null })
      const steps: Partial<UpdateStatus>[] = [{ percent: 48 }, { percent: null }, newer === 'fails' ? { state: 'failed', error: error('update_checksum') } : { state: 'installed' }]
      const step = () => { Object.assign(update, steps.shift()); if (steps.length) setTimeout(step, 1000); else resolve(null) }
      setTimeout(step, 1000)
    }),
    'app.updateStatus': () => update,
    'circuit.list': () => circuits.map(({ id, name }) => ({ id, name })),
    'circuit.show': p => circuit(p.circuit),
    'price.list': p => circuit(p.circuit).prices ?? [],
    'price.create': ({ circuit: id, ...p }) => { setPrice(circuit(id), { ...p, id: ++next }); return { id: next } },
    'price.change': ({ price, ...p }) => { const c = ofPrice(price); setPrice(c, { ...c.prices!.find(x => x.id === price)!, ...p }); return null },
    'price.delete': p => { const c = ofPrice(p.price); c.prices = c.prices!.filter(x => x.id !== p.price); return null },
    'circuit.create': p => { const name = freeName(p.name); circuits.push({ id: ++next, name, meters: [] }); return { id: next } },
    'circuit.rename': p => { const c = circuit(p.circuit); if (c.name !== p.name.trim()) c.name = freeName(p.name); return null },
    'circuit.delete': p => {
      const c = circuit(p.circuit)
      const prices = c.prices?.length ?? 0
      if (!p.confirm && (c.meters.length || prices)) refuse('confirm', { name: c.name, meters: c.meters.length, readings: c.meters.flatMap(m => m.readings).length, prices })
      circuits.splice(circuits.indexOf(c), 1)
      return null
    },
    'meter.create': p => { change(circuit(p.circuit), ms => ms.push({ id: ++next, number: p.number.trim(), ht: p.ht, installed: p.installed, start: p.start, removed: p.removed, readings: [] })); return { id: next } },
    'meter.change': ({ meter, ...p }) => { if (p.number) p.number = p.number.trim(); change(ofMeter(meter), ms => Object.assign(ms.find(m => m.id === meter)!, p)); return null },
    'meter.replace': p => {
      const old = circuit(p.circuit).meters.find(m => !m.removed)!
      const meters = change(circuit(p.circuit), ms => {
        ms.find(m => m.id === old.id)!.removed = { date: p.date, values: p.end }
        ms.push({ id: ++next, number: p.number.trim(), ht: p.ht, installed: p.date, start: p.start, removed: null, readings: [] })
      })
      return { id: next, unusually_high: since(meters, old.id, p.date).unusually_high }
    },
    'meter.delete': p => {
      const c = ofMeter(p.meter)
      const m = c.meters.find(m => m.id === p.meter)!
      if (!p.confirm && m.readings.length) refuse('confirm', { name: m.number, meters: 1, readings: m.readings.length, prices: 0 })
      change(c, ms => ms.splice(ms.findIndex(m => m.id === p.meter), 1))
      return null
    },
    'reading.check': p => since(change(ofMeter(p.meter), add(p, 0), true), p.meter, p.date),
    'reading.create': p => ({ id: ++next, unusually_high: since(change(ofMeter(p.meter), add(p, next)), p.meter, p.date).unusually_high }),
    'reading.change': p => {
      const meter = ofReading(p.reading).id
      const meters = change(ofMeter(meter), ms => Object.assign(ms.flatMap(m => m.readings).find(r => r.id === p.reading)!, { date: p.date, values: p.values }))
      return { id: p.reading, unusually_high: since(meters, meter, p.date).unusually_high }
    },
    'reading.delete': p => { change(ofMeter(ofReading(p.reading).id), ms => { for (const m of ms) m.readings = m.readings.filter(r => r.id !== p.reading) }); return null },
    'consumption.years': p => years(circuit(p.circuit)),
    'consumption.all': () => totals(circuits),
    'consumption.entries': p => entries(circuit(p.circuit).meters),
    'settings.show': () => settings,
    'settings.change': p => (settings = { ...settings, ...p }),
    'settings.reset': () => (settings = { language: null, accent: null, dark: null, server: null }),
    // A server named "offline" cannot be reached.
    'storage.check': p => (p.server.host === 'offline' ? refuse('unreachable') : null),
    'storage.reopen': () => settings,
    'storage.change': p => {
      if (p.server?.host === 'offline') refuse('unreachable')
      const meters = circuits.flatMap(c => c.meters)
      const count = { circuits: circuits.length, meters: meters.length, readings: meters.flatMap(m => m.readings).length, prices: circuits.flatMap(c => c.prices).length }
      if (p.server && !settings.server && !p.local && circuits.length) refuse('local_data', count)
      return (settings = { ...settings, server: p.server })
    },
  }
  mockIPC((cmd, args) => {
    if (cmd === 'appearance') return look
    const { id, params } = args as { id: string, params: any }
    const command = commands[id]
    if (cmd !== 'run' || !command) throw new Error(`no mock for ${cmd} ${id}`)
    // As the real one: a copy, never the mock's own objects.
    const copy = (value: unknown) => JSON.parse(JSON.stringify(value)) as unknown
    const answer = command(params)
    return answer instanceof Promise ? answer.then(copy) : copy(answer)
  })
}
