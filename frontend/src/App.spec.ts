import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { DOMWrapper, enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import App from './App.vue'
import { date, today } from './format'
import i18n, { setLanguage } from './i18n'
import { installMock, sample } from './mock'
import vuetify from './plugins/vuetify'

// jsdom lacks these; Vuetify's menus and dialogs need them.
vi.stubGlobal('ResizeObserver', class { observe () {} unobserve () {} disconnect () {} })
vi.stubGlobal('visualViewport', new EventTarget())

enableAutoUnmount(afterEach)
beforeEach(() => { vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'Date'], now: new Date(2026, 11, 21, 0, 30) }); vi.spyOn(navigator, 'languages', 'get').mockReturnValue(['de-DE']) })
afterEach(() => { clearMocks(); vi.useRealTimers(); vi.restoreAllMocks(); document.body.innerHTML = '' })

/** The whole page: dialogs and menus are outside the app's element. */
const page = new DOMWrapper(document.body)
const dialog = () => page.find('.v-dialog.v-overlay--active')
const settle = async () => { await flushPromises(); await vi.advanceTimersByTimeAsync(400); await flushPromises() }
async function start () {
  setLanguage(null)
  mount(App, { global: { plugins: [i18n, vuetify] }, attachTo: document.body })
  await settle()
}
async function click (text: string, selector = 'button, .v-list-item') {
  const el = page.findAll(selector).filter(b => b.text().includes(text) || b.attributes('aria-label')?.includes(text)).at(-1)
  if (!el) throw new Error(`no "${text}" in: ${page.text()}`)
  await el.trigger('click')
  await settle()
}
async function type (label: string, value: string) {
  const field = page.findAll('.v-text-field').filter(f => f.find('label').text().startsWith(label)).at(-1)
  if (!field) throw new Error(`no field "${label}"`)
  await field.find('input').setValue(value)
  await settle()
}
const submit = async () => { await dialog().find('form').trigger('submit'); await settle() }

describe('the window', () => {
  it('starts empty, in the language of the system or of the settings', async () => {
    installMock([])
    await start()
    expect(page.text()).toContain('Noch kein Stromkreis angelegt')
    await click('Einstellungen')
    await click('English')
    expect(document.documentElement.lang).toBe('en')
    expect(page.text()).toContain('Same as system')
    await click('Same as system', '[aria-label="Language"] button')
    expect(page.text()).toContain('Sprache')
  })

  it('shows the installed version and what it brought, older ones on request', async () => {
    installMock([])
    await start()
    await click('Version 26.53.01')
    expect(dialog().text()).toContain('Installierte Version: 26.53.01')
    expect(dialog().text()).toContain('Behoben')
    expect(dialog().find('strong').text()).toBe('Menu:')
    expect(dialog().find('code').text()).toBe('run <id> -')
    expect(dialog().find('li b').exists()).toBe(false)
    expect(dialog().text()).not.toContain('The first release.')
    await click('Ältere Versionen')
    expect(dialog().text()).toContain('The first release.')
  })

  it('offers a newer version in the menu and installs it with its progress', async () => {
    installMock([], null, 'installs')
    await start()
    expect(page.text(), 'still to be read').toContain('Version 26.53.01')
    await click('Update 27.02.01 installieren')
    expect(dialog().text()).toContain('Neu in 27.02.01')
    expect(dialog().find('li b').exists()).toBe(false)
    await vi.advanceTimersByTimeAsync(1000)
    expect(dialog().text()).toContain('Wird geladen… 48')
    await vi.advanceTimersByTimeAsync(3000)
    await settle()
    expect(dialog().text()).toContain('powerCon 27.02.01 ist installiert. Bitte powerCon neu starten.')
    expect(page.find('.v-navigation-drawer').text()).toContain('Bitte neu starten')
  })

  it('takes no late answer for how an install ended', async () => {
    installMock([], null, 'installs')
    await start()
    const tauri = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: object) => Promise<unknown> } }).__TAURI_INTERNALS__
    const invoke = tauri.invoke
    let isSlow = true
    tauri.invoke = async (cmd, args) => {
      const answer = await invoke(cmd, args)
      if (isSlow && (args as { id?: string } | undefined)?.id === 'app.updateStatus') {
        isSlow = false
        await new Promise(resolve => setTimeout(resolve, 5000))
      }
      return answer
    }
    await click('Update 27.02.01 installieren')
    await vi.advanceTimersByTimeAsync(8000)
    await settle()
    expect(dialog().text()).toContain('powerCon 27.02.01 ist installiert.')
  })

  it('says why an install failed and offers to try again', async () => {
    vi.spyOn(navigator, 'languages', 'get').mockReturnValue(['en-GB'])
    installMock([], null, 'fails')
    await start()
    await click('Install update 27.02.01')
    await vi.advanceTimersByTimeAsync(4000)
    await settle()
    expect(dialog().text()).toContain('The download is damaged.')
    expect(dialog().text()).toContain('releases/tag/27.02.01')
    expect(dialog().text()).toContain('Try again')
    expect(page.find('.v-navigation-drawer').text()).toContain('Update failed')
  })

  it('offers no install where it cannot work, and searches on request', async () => {
    installMock([], null, 'blocked')
    await start()
    await click('Version 26.53.01')
    expect(dialog().text()).toContain('nicht in seinen Ordner schreiben')
    expect(dialog().text()).not.toContain('Update 27.02.01 installieren')
    await click('Nach Updates suchen')
    expect(dialog().text()).toContain('Neu in 27.02.01')

    document.body.innerHTML = ''
    clearMocks()
    installMock([])
    await start()
    await click('Version 26.53.01')
    expect(dialog().text()).toContain('powerCon ist aktuell')
  })

  it('has the release notes also when the data cannot be read', async () => {
    mockIPC((cmd, args) => {
      const { id } = (args ?? {}) as { id?: string }
      if (cmd === 'appearance') return null
      if (id === 'settings.show') return { language: 'en', accent: null, dark: null, server: null }
      if (id === 'app.releaseNotes') return [{ version: '26.53.01', date: '2026-12-28', running: true, sections: [] }]
      throw { code: 'newer', args: {}, message: 'newer' }
    })
    await start()
    await click('Version 26.53.01')
    expect(dialog().text()).toContain('Installed version: 26.53.01')
    expect(dialog().text()).not.toContain('Older versions')
  })

  /** The answer of a command when there are no circuits. */
  const nothing = (id?: string) => (id === 'circuit.all' ? { circuits: [], totals: [], totals_error: null } : [])

  it('offers to replace settings that cannot be read', async () => {
    let broken = true
    mockIPC((cmd, args) => {
      const { id } = (args ?? {}) as { id?: string }
      if (cmd === 'appearance') return null
      if (id === 'settings.reset') { broken = false; return { language: null, accent: null, dark: null, server: null } }
      if (broken) throw { code: 'config', args: {}, message: 'config.json: expected value' }
      return nothing(id)
    })
    await start()
    expect(page.find('[role="alert"]').text()).toContain('config.json: expected value')
    await click('Einstellungen ersetzen')
    expect(page.find('[role="alert"]').exists()).toBe(false)
    expect(page.text()).toContain('Noch kein Stromkreis angelegt')
  })

  it.each([
    ['offers to replace settings that broke while the window was open', true],
    ['says why settings cannot be saved, without offering to replace them', false]
  ])('%s', async (_, broken) => {
    let failed = false
    mockIPC((cmd, args) => {
      const { id } = (args ?? {}) as { id?: string }
      if (cmd === 'appearance') return null
      if (id === 'settings.change') failed = true
      if (id === 'settings.change' || (id === 'settings.show' && failed && broken)) throw { code: 'config', args: {}, message: 'config.json: no' }
      return id === 'settings.show' ? { language: null, accent: null, dark: null, server: null } : nothing(id)
    })
    await start()
    await click('Einstellungen')
    await click('English')
    expect(page.find('[role="alert"]').text()).toContain('config.json: no')
    expect(page.text().includes('Replace settings') || page.text().includes('Einstellungen ersetzen')).toBe(broken)
  })

  it('offers to replace settings that broke before a storage change', async () => {
    let broken = false
    mockIPC((cmd, args) => {
      const { id } = (args ?? {}) as { id?: string }
      if (cmd === 'appearance') return null
      if (id === 'storage.change') broken = true
      if (broken && (id === 'storage.change' || id === 'settings.show')) throw { code: 'config', args: {}, message: 'config.json: no' }
      return id === 'settings.show' ? { language: null, accent: null, dark: null, server: { kind: 'postgres', host: 'db', port: 5432, database: 'power', user: 'me', tls: true } } : nothing(id)
    })
    await start()
    await click('Einstellungen')
    await click('Auf diesem Computer')
    await click('Diesen Speicherort verwenden')
    expect(page.text()).toContain('Einstellungen ersetzen')
  })

  it('shows why the data cannot be read', async () => {
    mockIPC(() => { throw { code: 'storage', args: {}, message: 'disk full' } })
    await start()
    expect(page.find('[role="alert"]').text()).toContain('Die Daten sind nicht lesbar oder nicht speicherbar: disk full')
    expect(page.text()).not.toContain('Noch kein Stromkreis angelegt')
  })

  it('creates a circuit with a meter, replaces the meter and deletes the circuit', async () => {
    const data: ReturnType<typeof sample> = []
    installMock(data)
    await start()
    await click('Stromkreis anlegen…')
    await submit()
    expect(page.text(), 'a name is needed').toContain('Bitte ausfüllen')
    await type('Name', 'Wärmepumpe')
    await submit()
    await click('Zähler anlegen…')
    await type('Zählernummer', 'A1')
    await type('Eingebaut am', '31.12.2025')
    await type('Anfangsstand', '1.000,5')
    await submit()
    expect(data[0]?.meters[0]).toMatchObject({ number: 'A1', installed: '2025-12-31', start: { '1.8.0': 1_000_500 }, removed: null })

    await click('Zähler wechseln…')
    await type('Endstand alt', '900')
    await type('Neue Zählernummer', 'B2')
    await type('Anfangsstand neu', '0')
    await submit()
    expect(dialog().text()).toContain('900 kWh am 21.12.2026 ist kleiner als 1.000,5 kWh am 31.12.2025')
    await type('Endstand alt', '1.900')
    await submit()
    expect(data[0]?.meters.map(m => m.removed?.date)).toEqual(['2026-12-21', undefined])

    await click('Mehr zum Stromkreis')
    await click('Stromkreis löschen…')
    expect(dialog().text()).toContain('2 Zähler und 0 Ablesungen')
    await submit()
    expect(data).toEqual([])
  })

  it('checks readings while typing and saves the good ones', async () => {
    const data = sample()
    installMock(data)
    await start()
    expect(page.text()).toContain('2025: 4.032 kWh')
    await click('Ablesen')
    expect(page.find<HTMLInputElement>('.day input').element.value, 'today, also after midnight').toBe(date(today()))
    await type('1.8.0', '4.000')
    expect(page.text()).toContain('ist kleiner als 4.900,5 kWh am 29.12.2025')
    await type('1.8.1 HT', '3.100')
    expect(page.text()).toContain('Bitte beide Werte eingeben')
    await type('1.8.2 NT', '1.700')
    expect(page.text()).toContain('2.400 kWh seit 31.12.2025')
    await click('Einstellungen')
    await click('Haushalt', '.v-list-item')
    await click('Ablesen')
    expect(page.find<HTMLInputElement>('[aria-label="Wallbox"] input').element.value, 'kept while looking elsewhere').toBe('4.000')
    await click('1 Ablesung speichern')
    await page.find('form').trigger('submit')
    await settle()
    expect(data[0]?.meters[1]?.readings.at(-1)).toMatchObject({ date: '2026-12-21', values: { '1.8.1': 3_100_000, '1.8.2': 1_700_000 } })
    expect(data[1]?.meters[0]?.readings).toHaveLength(2)
    expect(page.find<HTMLInputElement>('[aria-label="Wallbox"] input').element.value, 'the refused one stays').toBe('4.000')
  })

  it('corrects and deletes a reading and shows the reading years', async () => {
    const data = sample()
    installMock(data)
    await start()
    await click('Wallbox')
    await click('Ablesungen', '.v-tab')
    await click('Mehr zur Ablesung vom 29.12.2025')
    await click('Korrigieren…')
    await type('Zähler ISK', '4.800')
    await submit()
    expect(data[1]?.meters[0]?.readings[1]?.values).toEqual({ '1.8.0': 4_800_000 })
    await click('Verlauf', '.v-tab')
    expect(page.text()).toContain('Seit 29.12.2025: noch keine Jahresablesung')
    await click('Ablesungen', '.v-tab')
    await click('Mehr zur Ablesung vom 29.12.2025')
    await click('Löschen…')
    await submit()
    expect(data[1]?.meters[0]?.readings).toHaveLength(1)
  })

  it('adds a reading to a meter no longer in use, which splits its reading years', async () => {
    const data = sample()
    const old = data[0]!.meters[0]!
    old.readings = []
    installMock(data)
    await start()
    await click('Verlauf', '.v-tab')
    expect(page.findAll('tbody tr')).toHaveLength(1)
    await click('Mehr zu Zähler EMH')
    await click('Ablesung nachtragen…')
    await type('Datum', '30.12.2024')
    await type('Zähler EMH 4821 7730, 1.8.1', '43.300')
    await type('Zähler EMH 4821 7730, 1.8.2', '33.400')
    await submit()
    expect(data[0]?.meters[0]?.readings).toMatchObject([{ date: '2024-12-30', values: { '1.8.1': 43_300_000, '1.8.2': 33_400_000 } }])
    expect(page.findAll('tbody tr')).toHaveLength(2)
  })

  it('puts a removed meter back in use', async () => {
    const data = sample()
    data[0]?.meters.pop()
    installMock(data)
    await start()
    await click('Mehr zu Zähler EMH')
    await click('Bearbeiten…')
    await dialog().find('.v-checkbox input').setValue(false)
    await submit()
    expect(data[0]?.meters[0]).toMatchObject({ number: 'EMH 4821 7730', removed: null })
  })

  it('creates a price period in cents and shows what a circuit cost', async () => {
    const data = sample()
    installMock(data)
    await start()
    expect(page.text(), 'no price is not 0 €').toContain('2025: 1.601 kWh, Preis fehlt')
    await click('Wallbox')
    await click('Strompreise')
    await click('Zeitraum anlegen…')
    await type('Gültig ab', '01.01.2024')
    await type('Arbeitspreis', '32,5')
    await type('Grundpreis', '10')
    await submit()
    expect(data[1]?.prices).toMatchObject([{ from: '2024-01-01', energy: { normal: 325_000 }, base: 10_000_000 }])
    expect(page.text()).toContain('32,50')
    await click('Wallbox', '.v-navigation-drawer .v-list-item')
    // 1600,5 kWh × 32,5 ct + 12 × 10 €
    expect(page.text()).toContain('640,16\xa0€')
    await click('Alle Stromkreise')
    expect(page.text()).toContain('Verteilung 2025')
    expect(page.text(), 'HT/NT of the household').toContain('Anteil Niedertarif')

    await click('Strompreise')
    await click('Wallbox', '.v-navigation-drawer .v-list-item')
    await click('Strompreise')
    await click('Mehr zum Preiszeitraum ab 01.01.2024')
    await click('Bearbeiten…')
    await click('HT und NT')
    await type('HT', '30')
    await type('NT', '20,1234')
    await submit()
    expect(data[1]?.prices?.[0]?.energy).toEqual({ ht: 300_000, nt: 201_234 })
    await click('Mehr zum Preiszeitraum ab 01.01.2024')
    await click('Löschen…')
    await submit()
    expect(data[1]?.prices).toEqual([])
  })

  it('shows the worked example of docs/concept.md as the core calculates it', async () => {
    // Answers of powercon-cli for that example, unchanged.
    const core: Record<string, unknown> = {"circuit.all":{"circuits":[{"id":1,"name":"Beispiel","meters":[{"id":1,"number":"A","ht":"1.8.1","installed":"2024-12-31","start":{"1.8.0":1000000},"removed":null,"readings":[{"id":1,"date":"2025-12-31","values":{"1.8.0":4650000}}]}],"prices":[{"id":1,"from":"2024-12-31","energy":{"normal":300000},"base":10000000},{"id":2,"from":"2025-07-01","energy":{"normal":400000},"base":10000000}],"years":{"years":[{"first_year":2025,"year":2025,"from":"2024-12-31","to":"2025-12-31","days":365,"normal":3650000,"ht":0,"nt":0,"total":3650000,"per_day":10000,"per_365_days":3650000,"nt_share":null,"cost":{"normal":1278000000,"ht":0,"nt":0,"base":120000000,"total":1398000000},"cost_per_day":3830137,"price_missing":false,"calculated":true,"change":null,"cost_change":null}],"open_since":"2025-12-31"},"entries":[{"kind":"start","meter":1,"reading":null,"date":"2024-12-31","values":{"1.8.0":1000000},"used":null},{"kind":"reading","meter":1,"reading":1,"date":"2025-12-31","values":{"1.8.0":4650000},"used":3650000}],"error":null,"unreadable":false}],"totals":[{"first_year":2025,"year":2025,"normal":3650000,"ht":0,"nt":0,"total":3650000,"per_day":10000,"nt_share":null,"cost":{"normal":1278000000,"ht":0,"nt":0,"base":120000000,"total":1398000000},"cost_per_day":3830137,"price_missing":false,"calculated":true,"incomplete":false,"change":null,"cost_change":null,"circuits":[{"circuit":1,"name":"Beispiel","total":3650000,"share":1000,"cost":1398000000,"price_missing":false}]}],"totals_error":null},"settings.show":{"language":null,"accent":null,"dark":null}}
    mockIPC((cmd, args) => (cmd === 'run' ? structuredClone(core[(args as { id: string }).id]) : null))
    await start()
    for (const text of ['2025: 3.650 kWh, 1.398,00\xa0€', 'berechnet', '10 kWh', '3,83\xa0€ je Tag']) expect(page.text()).toContain(text)
    await click('Alle Stromkreise')
    expect(page.text()).toContain('1.398,00\xa0€')
  })

  it('shows the change against the year before and marks calculated costs', async () => {
    const data = sample()
    data[0]!.prices!.push({ id: 2, from: '2025-07-01', energy: { normal: 400_000 }, base: 12_000_000 })
    installMock(data)
    await start()
    expect(page.text()).toMatch(/[+−-]\d+(,\d)?\s%/)
    expect(page.text()).toContain('berechnet')
  })

  /** The core cannot read all of "Haushalt"; `left` is what else it answers for it. */
  function spoil (left: object) {
    const tauri = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: object) => Promise<unknown> } }).__TAURI_INTERNALS__
    const invoke = tauri.invoke
    tauri.invoke = async (cmd, args) => {
      const answer = await invoke(cmd, args)
      if ((args as { id?: string } | undefined)?.id !== 'circuit.all') return answer
      const all = answer as { circuits: { name: string }[] }
      if (!all.circuits.some(c => c.name === 'Haushalt')) return all
      const error = { code: 'storage', args: {}, message: 'bad row' }
      const spoilt = { prices: [], years: { years: [], open_since: null }, entries: [], error, ...left }
      return {
        circuits: all.circuits.map(c => (c.name === 'Haushalt' ? { ...c, ...spoilt } : c)),
        totals: [],
        totals_error: { ...error, args: { circuit: 'Haushalt' } },
      }
    }
  }

  it('loads the other circuits when the prices of one cannot be read, and names it', async () => {
    installMock()
    spoil({})
    await start()
    expect(page.text()).toContain('Wallbox')
    expect(page.find('[role="alert"]').text()).toContain('bad row')
    await click('Alle Stromkreise')
    expect(page.find('[role="alert"]').text()).toContain('Haushalt: Die Daten')
    await click('Strompreise')
    expect(page.text()).not.toContain('Noch kein Preiszeitraum angelegt')
    await click('Haushalt', '.v-navigation-drawer .v-list-item')
    await click('Mehr zum Stromkreis')
    await click('Stromkreis löschen')
    expect(page.text()).toContain('Auch die Preiszeiträume werden gelöscht.')
  })

  /** Answers a command with an error where `refuse` names one; `sent` lists every command. */
  function refuseWhere (refuse: (id: string) => object | undefined) {
    const tauri = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: object) => Promise<unknown> } }).__TAURI_INTERNALS__
    const invoke = tauri.invoke
    const sent: string[] = []
    tauri.invoke = (cmd, args) => {
      const { id = '' } = (args ?? {}) as { id?: string }
      sent.push(id)
      const error = refuse(id)
      return error ? Promise.reject(error) : invoke(cmd, args)
    }
    return sent
  }

  it('loads the other circuits when the meters of one cannot be read, and lets it be deleted', async () => {
    const data = sample()
    installMock(data)
    spoil({ meters: [], unreadable: true })
    await start()
    expect(page.find('.v-navigation-drawer').text()).toContain('Wallbox')
    expect(page.find('[role="alert"]').text()).toContain('bad row')
    expect(page.text(), 'unknown is not none').not.toContain('Zähler anlegen')
    await click('Ablesen')
    expect(page.find('[aria-label="Wallbox"]').exists()).toBe(true)
    expect(page.find('.v-alert').text(), 'missing here').toContain('Haushalt: Die Daten')
    await click('Haushalt', '.v-navigation-drawer .v-list-item')
    await click('Mehr zum Stromkreis')
    await click('Stromkreis löschen')
    expect(dialog().text()).toContain('Wie viele es sind, lässt sich nicht lesen.')
    expect(dialog().text()).not.toContain('0 Zähler')
    await submit()
    expect(data.map(c => c.name)).toEqual(['Wallbox'])
  })

  it('takes a lost connection for no fault of a circuit', async () => {
    installMock()
    refuseWhere(id => (id === 'circuit.all' ? { code: 'unreachable', args: {}, message: 'gone' } : undefined))
    await start()
    expect(page.findAll('[role="alert"]').map(a => a.text())).toEqual([expect.stringContaining('nicht erreichbar: gone')])
    expect(page.text()).toContain('Speicherort ändern')
  })

  it('follows a storage that another powerCon changed and sends it nothing typed for the old one', async () => {
    const data = sample()
    installMock(data)
    await start()
    await click('Ablesen')
    await type('1.8.0', '5.000')
    await type('1.8.1 HT', '3.100')
    await type('1.8.2 NT', '1.700')
    let isOld = true
    const sent = refuseWhere(id => {
      if (id === 'storage.reopen') isOld = false
      return isOld && /^(circuit|reading|price|consumption)/.test(id) ? { code: 'switched', args: {}, message: '' } : undefined
    })
    await click('2 Ablesungen speichern')
    expect(sent.filter(id => id === 'reading.create')).toHaveLength(1)
    expect(sent.filter(id => id === 'storage.reopen')).toHaveLength(1)
    expect(data[1]?.meters[0]?.readings).toHaveLength(2)
    expect(page.find<HTMLInputElement>('[aria-label="Wallbox"] input').element.value).toBe('')
    expect(page.find('.v-alert').text()).toContain('Der Speicherort wurde außerhalb dieses Fensters gewechselt')
    await click('Schließen')
    expect(page.find('.v-alert').exists()).toBe(false)
  })

  it('offers the entries of a row menu as menu items', async () => {
    installMock()
    await start()
    await click('Mehr zum Stromkreis')
    expect(page.find('[role="menu"]').exists()).toBe(true)
    expect(page.findAll('[role="menuitem"]').length).toBeGreaterThan(1)
    expect(page.find('[role="menu"] [role="listitem"]').exists()).toBe(false)
  })

  it.each([
    ['Mehr zum Stromkreis', 'Umbenennen'],
    ['Strompreise', 'Mehr zum Preis']
  ])('gives the focus back to the menu button after a dialog from a row menu (%s)', async (first, second) => {
    installMock()
    await start()
    if (first === 'Strompreise') await click(first)
    const label = first === 'Strompreise' ? second : first
    const button = page.find(`button[aria-label*="${label}"]`)
    await button.trigger('click')
    await settle()
    const item = page.findAll('[role="menuitem"]')[0]!
    ;(item.element as HTMLElement).focus()
    await item.trigger('click')
    await settle()
    await click('Abbrechen')
    expect(document.activeElement).toBe(button.element)
  })

  it('checks and changes the storage, and leads there when the server cannot be reached', async () => {
    installMock([])
    await start()
    await click('Einstellungen')
    await click('PostgreSQL')
    await click('Verbindung prüfen')
    expect(page.text()).toContain('Bitte ausfüllen')
    await type('Server', 'offline')
    await type('Datenbank', 'powercon')
    await type('Benutzer', 'ich')
    await type('Passwort', 'geheim')
    expect(page.text()).not.toContain('Ohne Verschlüsselung kann jeder')
    await page.find('input[value="off"]').setValue(true)
    await settle()
    expect(page.text()).toContain('Ohne Verschlüsselung kann jeder im Netzwerk Passwort und Daten mitlesen')
    await click('Verbindung prüfen')
    expect(page.text()).toContain('Der Datenbankserver ist nicht erreichbar')
    await type('Server', 'db.local')
    await click('Verbindung prüfen')
    expect(page.text()).toContain('Die Verbindung funktioniert.')
    await click('Diesen Speicherort verwenden')
    expect(page.text()).toContain('Speicherort gewechselt')
    expect((page.find('input[type="password"]').element as HTMLInputElement).value).toBe('')

    clearMocks()
    mockIPC((cmd, args) => {
      if ((args as { id?: string }).id === 'circuit.all') throw { code: 'unreachable', args: {}, message: 'connection refused' }
      return cmd === 'run' && (args as { id: string }).id === 'settings.show' ? { language: null, accent: null, dark: null, server: null } : null
    })
    await start()
    expect(page.text()).toContain('Der Datenbankserver ist nicht erreichbar: connection refused')
    await click('Speicherort ändern')
    expect(page.text()).toContain('Auf diesem Computer')
  })

  it('asks whether an empty server takes the local data', async () => {
    installMock()
    await start()
    const tauri = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: object) => Promise<unknown> } }).__TAURI_INTERNALS__
    const invoke = tauri.invoke
    const sent: unknown[] = []
    tauri.invoke = (cmd, args) => {
      const { id, params } = (args ?? {}) as { id?: string, params?: { local?: string, password?: string } }
      if (id === 'storage.change') sent.push([params?.local, params?.password])
      return invoke(cmd, args)
    }
    await click('Einstellungen')
    await click('PostgreSQL')
    await type('Server', 'db.local')
    await type('Datenbank', 'powercon')
    await type('Benutzer', 'ich')
    await type('Passwort', 'geheim')
    await click('Diesen Speicherort verwenden')
    expect(dialog().text()).toContain('Auf diesem Computer gibt es Stromkreise (')
    await click('Abbrechen')
    expect(page.text()).not.toContain('Speicherort gewechselt')
    await click('Diesen Speicherort verwenden')
    await click('Kopieren und wechseln')
    expect(page.text()).toContain('Daten kopiert und Speicherort gewechselt')
    expect(sent).toEqual([[undefined, 'geheim'], [undefined, 'geheim'], ['copy', 'geheim']])
    await click('Auf diesem Computer')
    await click('Diesen Speicherort verwenden')
    await click('PostgreSQL')
    await type('Server', 'db.local')
    await type('Datenbank', 'powercon')
    await type('Benutzer', 'ich')
    await click('Diesen Speicherort verwenden')
    await click('Leer beginnen')
    expect(sent.at(-1)).toEqual(['leave', undefined])
  })

  it('does not keep the question about the local data after the settings were left', async () => {
    installMock()
    await start()
    const { release } = holdBack('storage.change')
    await click('Einstellungen')
    await click('PostgreSQL')
    await type('Server', 'db.local')
    await type('Datenbank', 'powercon')
    await type('Benutzer', 'ich')
    await click('Diesen Speicherort verwenden')
    await openRead()
    await release()
    expect(page.find('[role="alert"]').text()).toContain('Der Speicherort wurde nicht gewechselt. Die Datenbank auf dem Server ist leer')
    await click('Einstellungen')
    expect(page.text()).not.toContain('Kopieren und wechseln')
    expect(page.find<HTMLInputElement>('.v-card input[type="text"]').element.value).toBe('db.local')
  })

  it('says where entries go while a new storage connects, and then shows nothing of the old one', async () => {
    installMock()
    await start()
    const tauri = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: object) => Promise<unknown> } }).__TAURI_INTERNALS__
    const invoke = tauri.invoke
    let finish = () => {}
    tauri.invoke = async (cmd, args) => {
      if (['storage.change', 'circuit.all'].includes((args as { id?: string } | undefined)?.id ?? '')) await new Promise<void>(resolve => { finish = resolve })
      return invoke(cmd, args)
    }
    await click('Einstellungen')
    await click('Diesen Speicherort verwenden')
    expect(page.text()).toContain('landet noch am bisherigen')
    finish()
    await settle()
    expect(page.text()).not.toContain('landet noch am bisherigen')
    expect(page.text()).not.toContain('Wallbox')
    finish()
    await settle()
    expect(page.text()).toContain('Wallbox')
  })

  /** Holds back the answer of command `held` until `release`; `sent` lists every command. */
  function holdBack (held: string) {
    const tauri = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: object) => Promise<unknown> } }).__TAURI_INTERNALS__
    const invoke = tauri.invoke
    const sent: string[] = []
    const waiting: (() => void)[] = []
    tauri.invoke = async (cmd, args) => {
      const id = (args as { id?: string } | undefined)?.id ?? ''
      sent.push(id)
      if (id === held) await new Promise<void>(resolve => { waiting.push(resolve) })
      return invoke(cmd, args)
    }
    return { sent, release: async () => { waiting.splice(0).forEach(resolve => resolve()); await settle() } }
  }
  /** "Ablesen" is reached from a circuit. */
  const openRead = async () => { await click('Haushalt', '.v-navigation-drawer .v-list-item'); await click('Ablesen') }
  const wallbox = () => page.find<HTMLInputElement>('[aria-label="Wallbox"] input').element.value
  const use = () => page.findAll('button').find(b => b.text().includes('Diesen Speicherort verwenden'))!

  it('drops what was typed for the meters of the storage it has left', async () => {
    installMock()
    await start()
    await openRead()
    await type('1.8.0', '5.000')
    await click('Einstellungen')
    await click('Diesen Speicherort verwenden')
    await openRead()
    expect(wallbox()).toBe('')
  })

  it('saves no reading while the storage is being changed', async () => {
    installMock()
    await start()
    const { sent, release } = holdBack('storage.change')
    await click('Einstellungen')
    await click('Diesen Speicherort verwenden')
    await openRead()
    await type('1.8.0', '5.000')
    await page.find('form').trigger('submit')
    await settle()
    expect(sent).not.toContain('reading.create')
    await release()
    expect(wallbox()).toBe('')
  })

  it('does not change the storage while readings are being saved', async () => {
    installMock()
    await start()
    const { sent, release } = holdBack('reading.create')
    await openRead()
    await type('1.8.0', '5.000')
    await page.find('form').trigger('submit')
    await settle()
    await click('Einstellungen')
    expect(use().attributes('disabled')).toBeDefined()
    await use().trigger('click')
    await settle()
    expect(sent).not.toContain('storage.change')
    await release()
    expect(use().attributes('disabled')).toBeUndefined()
  })

  it('tells why a change of the storage failed, also after the settings were left', async () => {
    installMock()
    await start()
    const { release } = holdBack('storage.change')
    await click('Einstellungen')
    await click('PostgreSQL')
    await type('Server', 'offline')
    await type('Datenbank', 'powercon')
    await type('Benutzer', 'ich')
    await click('Diesen Speicherort verwenden')
    await openRead()
    await click('Einstellungen')
    expect(use().classes(), 'still busy').toContain('v-btn--loading')
    expect(page.find<HTMLInputElement>('.v-card input[type="text"]').element.value, 'where it goes').toBe('offline')
    await openRead()
    await release()
    expect(page.find('[role="alert"]').text()).toContain('Der Speicherort wurde nicht gewechselt. Der Datenbankserver ist nicht erreichbar')
    await click('Einstellungen')
    expect(page.text()).toContain('Der Datenbankserver ist nicht erreichbar')
    expect(use().classes()).not.toContain('v-btn--loading')
    await openRead()
    expect(page.text(), 'gone once seen in the settings').not.toContain('Der Speicherort wurde nicht gewechselt')
  })

  it('reads the data again when it is not known whether a change was saved', async () => {
    installMock([])
    await start()
    const tauri = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: object) => Promise<unknown> } }).__TAURI_INTERNALS__
    const invoke = tauri.invoke
    tauri.invoke = async (cmd, args) => {
      const result = await invoke(cmd, args)
      if ((args as { id?: string } | undefined)?.id === 'circuit.create') throw { code: 'unconfirmed', args: {}, message: '' }
      return result
    }
    await click('Stromkreis anlegen')
    await type('Name', 'Garage')
    await submit()
    expect(dialog().text()).toContain('Bitte erst nachsehen')
    expect(page.find('.v-navigation-drawer').text()).toContain('Garage')
  })

  it('offers only the look the system does not decide', async () => {
    installMock([], { font: 'Cantarell', accent: '#3584e4', dark: true, css_accent: false })
    await start()
    await click('Einstellungen')
    expect(page.text()).toContain('Schrift, Akzentfarbe und hell/dunkel kommen vom System.')
    expect(page.text()).not.toContain('Orange')
    expect(document.documentElement.dataset.theme).toBe('blue-dark')
  })
})
