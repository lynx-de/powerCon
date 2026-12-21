// Design system "rust-ui": Vuetify options. Copy this whole folder to frontend/src/plugins/
// (vuetify.ts, design-system.css, tokens.css, fonts/, MDI-LICENSE.txt). Needs: vuetify ^4.4, @mdi/js.
import 'vuetify/styles'
import './tokens.css'
import './design-system.css'
import { ref, watchEffect } from 'vue'
import { createVuetify } from 'vuetify'
import { aliases, mdi } from 'vuetify/iconsets/mdi-svg'

// Appearance follows the system (font, accent, light/dark); the design's values are only the fallback.
// setLook() below takes what the shell could read; what it could not read becomes a setting in the app.

// Opaque values from tokens.css (Vuetify themes need hex). Translucent tokens (glass, overlay, *-soft, glow) stay in CSS.
const named = {
  blue: {
    light: { primary: '#1d4ed8', 'primary-text': '#1d4ed8', 'on-primary': '#ffffff', accent: '#2563eb', 'accent-text': '#1d4ed8', 'on-accent': '#ffffff' },
    // Open contrast point from the design: white on #60a5fa is 2.5:1 (proposal #0b1220, not decided yet).
    dark: { primary: '#60a5fa', 'primary-text': '#60a5fa', 'on-primary': '#ffffff', accent: '#3b82f6', 'accent-text': '#93c5fd', 'on-accent': '#0b1220' },
  },
  orange: {
    light: { primary: '#f57c00', 'primary-text': '#a85300', 'on-primary': '#1a0e05', accent: '#fb8c00', 'accent-text': '#9a4a00', 'on-accent': '#1a0e05' },
    dark: { primary: '#ffa94d', 'primary-text': '#ffa94d', 'on-primary': '#1a0e05', accent: '#fb8c00', 'accent-text': '#ffb74d', 'on-accent': '#1a0e05' },
  },
}
let accents: (typeof named)['blue'] = named.blue

// No green in rust-ui: success/info = primary (with a check/info icon), warning = accent-text, error = danger.
const colors = (mode: 'light' | 'dark') => {
  const a = accents[mode]
  const n = mode === 'light'
    ? { background: '#f4f6fa', surface: '#ffffff', text: '#111827', muted: '#5f6b7d', error: '#b91c1c', 'on-error': '#ffffff' }
    : { background: '#1e2128', surface: '#272b33', text: '#e5e7eb', muted: '#a3aab6', error: '#fc8181', 'on-error': '#1f0707' }
  return {
    ...a,
    background: n.background,
    surface: n.surface,
    'surface-bright': n.surface,
    'surface-light': n.background,
    'surface-variant': n.text, // tooltip: inverted, opaque bubble
    'on-surface-variant': n.background,
    'on-background': n.text,
    'on-surface': n.text,
    muted: n.muted,
    error: n.error,
    'on-error': n['on-error'],
    success: a.primary,
    'on-success': a['on-primary'],
    info: a.primary,
    'on-info': a['on-primary'],
    warning: a['accent-text'],
  }
}

// Hover feedback is the glow from design-system.css, so Vuetify's grey hover wash is off.
const states = { 'hover-opacity': 0, 'focus-opacity': 0.1, 'selected-opacity': 0.1, 'activated-opacity': 0.1, 'pressed-opacity': 0.12, 'disabled-opacity': 0.5 }

const vuetify = createVuetify({
  theme: {
    defaultTheme: 'system',
    themes: {
      light: { dark: false, colors: colors('light'), variables: { ...states, 'border-color': '#0f172a', 'border-opacity': 0.08, 'shadow-color': '#101828' } },
      dark: { dark: true, colors: colors('dark'), variables: { ...states, 'border-color': '#ffffff', 'border-opacity': 0.09, 'shadow-color': '#000000' } },
    },
  },
  icons: { defaultSet: 'mdi', aliases, sets: { mdi } },
  defaults: {
    global: { ripple: false },
    VAppBar: { flat: true, density: 'compact' },
    VNavigationDrawer: { floating: true, width: 232 },
    VBtn: { variant: 'flat', border: true }, // "default" button: solid with border; coloured buttons drop it in design-system.css
    VCard: { variant: 'flat' },
    VTextField: { variant: 'outlined', density: 'compact', color: 'primary-text' },
    VSelect: { variant: 'outlined', density: 'compact', color: 'primary-text' },
    VTextarea: { variant: 'outlined', density: 'compact', color: 'primary-text' },
    VAutocomplete: { variant: 'outlined', density: 'compact', color: 'primary-text' },
    VCheckbox: { color: 'primary', density: 'compact' },
    VRadioGroup: { color: 'primary', density: 'compact' },
    VSwitch: { color: 'primary', inset: true, density: 'compact' },
    VSlider: { color: 'primary', density: 'compact' },
    VDataTable: { density: 'compact', hover: true },
    VTable: { density: 'compact', hover: true },
    VList: { density: 'compact', color: 'primary-text' },
    VTabs: { color: 'primary-text', density: 'compact' },
    VChip: { size: 'small', variant: 'tonal' },
    VBadge: { color: 'accent' },
    VProgressLinear: { height: 6, rounded: true },
    VMenu: { transition: 'ru-pop' },
    VDialog: { transition: 'ru-modal', width: 420 },
    VSnackbar: { location: 'bottom end', timeout: 2200 },
    VTooltip: { location: 'top', openDelay: 150 },
  },
})

// --- Appearance from the system -------------------------------------------------------------
// accent: 'blue' | 'orange' (design fallback, blue default) or '#rrggbb' read from the system.
// dark: true/false from the system or the setting, null = follow prefers-color-scheme.
// font: the system's interface family, null = Noto Sans of the design (system-ui on Windows/macOS is passed as 'system-ui').
export type Look = { accent: 'blue' | 'orange' | string, dark: boolean | null, font: string | null }

const rgb = (hex: string) => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16))
const hexOf = (c: number[]) => '#' + c.map(x => Math.round(Math.min(255, Math.max(0, x))).toString(16).padStart(2, '0')).join('')
const lum = (hex: string) => {
  const [r, g, b] = rgb(hex).map(v => { const s = v / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4 })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
export const contrast = (a: string, b: string) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05) }
const mix = (a: string, b: string, t: number) => { const [p, q] = [rgb(a), rgb(b)]; return hexOf(p.map((v, i) => v + (q[i] - v) * t)) }
const rgba = (hex: string, a: number) => `rgba(${rgb(hex).join(',')},${a})`
// Moves the colour towards black (light) or white (dark) until it reaches the contrast on the surface.
export const readable = (hex: string, surface: string, min = 4.7) => {
  const to = lum(surface) > 0.5 ? '#000000' : '#ffffff'
  for (let t = 0; t <= 1; t += 0.05) { const c = mix(hex, to, t); if (contrast(c, surface) >= min) return c }
  return to
}
const onColour = (hex: string) => contrast(hex, '#ffffff') >= contrast(hex, '#111827') ? '#ffffff' : '#111827'

// The tokens tokens.css would hold for an accent of the system, on the blue theme's neutrals.
type Shades = { primary: string, 'primary-text': string, 'on-primary': string, accent: string, 'accent-text': string, 'on-accent': string }
export const derived = (hex: string, dark: boolean): Shades & { css: Record<string, string> } => {
  const surface = dark ? '#272b33' : '#ffffff', bg = dark ? '#1e2128' : '#f4f6fa'
  const text = readable(hex, surface)
  const primary = dark ? text : hex
  return {
    primary, 'primary-text': text, 'on-primary': onColour(primary), accent: hex, 'accent-text': text, 'on-accent': onColour(hex),
    css: {
      '--primary': primary, '--primary-text': text, '--on-primary': onColour(primary),
      '--accent': hex, '--accent-text': text, '--on-accent': onColour(hex),
      '--primary-soft': rgba(primary, dark ? 0.12 : 0.09), '--accent-soft': rgba(hex, dark ? 0.16 : 0.13),
      '--glow': `0 0 0 1px ${rgba(primary, dark ? 0.45 : 0.35)}, 0 0 ${dark ? 20 : 18}px ${rgba(primary, dark ? 0.35 : 0.28)}`,
      '--blob-1': mix(bg, hex, dark ? 0.22 : 0.25), '--blob-2': mix(bg, hex, dark ? 0.16 : 0.18),
    },
  }
}

const look = ref<Look>({ accent: 'blue', dark: null, font: null })
export function setLook (l: Look) { look.value = l }

watchEffect(() => {
  const { accent, dark } = look.value
  const own = accent.startsWith('#') && /^#[0-9a-fA-F]{6}$/.test(accent)
  for (const mode of ['light', 'dark'] as const) {
    const d = own ? derived(accent, mode === 'dark') : null
    const colours = d
      ? { primary: d.primary, 'primary-text': d['primary-text'], 'on-primary': d['on-primary'], accent: d.accent, 'accent-text': d['accent-text'], 'on-accent': d['on-accent'] }
      : (named[accent as 'blue' | 'orange'] ?? named.blue)[mode]
    accents = { ...accents, [mode]: colours }
    Object.assign(vuetify.theme.themes.value[mode].colors, colors(mode))
  }
  vuetify.theme.change(dark === null ? 'system' : dark ? 'dark' : 'light')
})

// tokens.css switches on <html data-theme>; keep it in step with Vuetify's light/dark (overlays are teleported into <body>, so they follow too).
// A system accent overrides the accent tokens inline on <html>, on top of the blue theme's neutrals.
watchEffect(() => {
  const root = document.documentElement, isDark = vuetify.theme.current.value.dark, { accent } = look.value
  const own = /^#[0-9a-fA-F]{6}$/.test(accent)
  root.dataset.theme = `${own ? 'blue' : accent}-${isDark ? 'dark' : 'light'}`
  const css: Record<string, string> = own ? derived(accent, isDark).css : {}
  for (const k of Object.keys(derived('#000000', false).css)) root.style.removeProperty(k)
  for (const [k, val] of Object.entries(css)) root.style.setProperty(k, val)
  const font = look.value.font
  if (font) root.style.setProperty('--font-sans', `${font === 'system-ui' ? font : JSON.stringify(font)}, "Noto Sans", system-ui, sans-serif`)
  else root.style.removeProperty('--font-sans')
})

export default vuetify
