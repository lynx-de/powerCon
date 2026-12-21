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
    const core: Record<string, unknown> = {"circuit.list":[{"id":1,"name":"Beispiel"}],"circuit.show":{"id":1,"name":"Beispiel","meters":[{"id":1,"number":"A","ht":"1.8.1","installed":"2024-12-31","start":{"1.8.0":1000000},"removed":null,"readings":[{"id":1,"date":"2025-12-31","values":{"1.8.0":4650000}}]}]},"price.list":[{"id":1,"from":"2024-12-31","energy":{"normal":300000},"base":10000000},{"id":2,"from":"2025-07-01","energy":{"normal":400000},"base":10000000}],"consumption.years":{"years":[{"first_year":2025,"year":2025,"from":"2024-12-31","to":"2025-12-31","days":365,"normal":3650000,"ht":0,"nt":0,"total":3650000,"per_day":10000,"per_365_days":3650000,"nt_share":null,"cost":{"normal":1278000000,"ht":0,"nt":0,"base":120000000,"total":1398000000},"cost_per_day":3830137,"price_missing":false,"calculated":true,"change":null,"cost_change":null}],"open_since":"2025-12-31"},"consumption.entries":[{"kind":"start","meter":1,"reading":null,"date":"2024-12-31","values":{"1.8.0":1000000},"used":null},{"kind":"reading","meter":1,"reading":1,"date":"2025-12-31","values":{"1.8.0":4650000},"used":3650000}],"consumption.all":[{"first_year":2025,"year":2025,"normal":3650000,"ht":0,"nt":0,"total":3650000,"per_day":10000,"nt_share":null,"cost":{"normal":1278000000,"ht":0,"nt":0,"base":120000000,"total":1398000000},"cost_per_day":3830137,"price_missing":false,"calculated":true,"incomplete":false,"change":null,"cost_change":null,"circuits":[{"circuit":1,"name":"Beispiel","total":3650000,"share":1000,"cost":1398000000,"price_missing":false}]}],"settings.show":{"language":null,"accent":null,"dark":null}}
    mockIPC((cmd, args) => (cmd === 'run' ? structuredClone(core[(args as { id: string }).id]) : null))
    await start()
    for (const text of ['2025: 3.650 kWh, 1.398,00\xa0€', 'berechnet', '10 kWh', '3,83\xa0€ je Tag']) expect(page.text()).toContain(text)
    await click('Alle Stromkreise')
    expect(page.text()).toContain('1.398,00\xa0€')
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
      if ((args as { id?: string }).id === 'circuit.list') throw { code: 'unreachable', args: {}, message: 'connection refused' }
      return cmd === 'run' && (args as { id: string }).id === 'settings.show' ? { language: null, accent: null, dark: null, server: null } : null
    })
    await start()
    expect(page.text()).toContain('Der Datenbankserver ist nicht erreichbar: connection refused')
    await click('Speicherort ändern')
    expect(page.text()).toContain('Auf diesem Computer')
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
