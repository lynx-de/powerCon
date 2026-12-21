// Font, accent and light/dark: the system's where it gives them, the settings' otherwise.
import { setLook } from './plugins/vuetify'
import type { Settings, SystemLook } from './types'

/** The CSS AccentColor of the webview as #rrggbb (macOS: the system's accent). */
function cssAccent (): string | null {
  const probe = document.createElement('div')
  probe.style.color = 'AccentColor'
  document.body.appendChild(probe)
  const m = getComputedStyle(probe).color.match(/\d+/g)
  probe.remove()
  return m && m.length >= 3 ? '#' + m.slice(0, 3).map(x => Number(x).toString(16).padStart(2, '0')).join('') : null
}

/** The accent the system gives (null: the settings offer blue/orange). */
export function systemAccent (sys: SystemLook | null): string | null {
  if (!sys) return null
  return sys.accent ?? (sys.css_accent && CSS.supports('color', 'AccentColor') ? cssAccent() : null)
}

/** Which settings the window offers: only what the system does not decide. */
export function offered (sys: SystemLook | null) {
  const accent = systemAccent(sys) === null
  return { accent, dark: accent || sys?.dark == null }
}

export function applyLook (sys: SystemLook | null, settings: Settings) {
  const accent = systemAccent(sys)
  setLook({
    accent: accent ?? (settings.accent === 'orange' ? 'orange' : 'blue'),
    dark: accent !== null && sys?.dark != null ? sys.dark : settings.dark ?? sys?.dark ?? null,
    font: sys?.font ?? null,
  })
}
