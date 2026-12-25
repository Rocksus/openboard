// Project themes, with the numbers of the Mac app (`ThemeBackground`) and the Linux port (`ui.rs`):
// the window takes the gradient at 0.25 + 0.55 × intensity, the page a wash of it at 0.22 × intensity.

import type { NewProject } from './types'

type Rgb = [number, number, number]

/** The system colors behind the stored tokens, light and dark. */
const TOKENS: Record<string, [string, string]> = {
  indigo: ['#5856D6', '#5E5CE6'],
  blue: ['#007AFF', '#0A84FF'],
  teal: ['#59ADC4', '#6AC4DC'],
  green: ['#28CD41', '#32D74B'],
  yellow: ['#FFCC00', '#FFD60A'],
  orange: ['#FF9500', '#FF9F0A'],
  red: ['#FF3B30', '#FF453A'],
  pink: ['#FF2D55', '#FF375F'],
  purple: ['#AF52DE', '#BF5AF2'],
  gray: ['#8E8E93', '#98989D'],
}

export const COLORS = Object.keys(TOKENS)
/** The ones a project can have. */
export const PROJECT_COLORS = ['indigo', 'blue', 'teal', 'green', 'orange', 'pink', 'purple', 'red']

export const token = (name: string, dark: boolean) => (TOKENS[name] ?? TOKENS.gray)![dark ? 1 : 0]

function rgb(hex: string): Rgb {
  const value = Number.parseInt(hex.slice(1), 16)
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255]
}

const gray = (v: number): Rgb => [v * 255, v * 255, v * 255]
const mix = (a: Rgb, b: Rgb, t: number): Rgb => [0, 1, 2].map((i) => a[i]! + (b[i]! - a[i]!) * t) as Rgb
const css = (c: Rgb) => `rgb(${c.map((v) => Math.round(v)).join(' ')})`

export const themeColors = (project: Pick<NewProject, 'theme_colors' | 'color'>, dark: boolean) =>
  project.theme_colors.length > 0 ? project.theme_colors : [token(project.color, dark)]

export type Theme = Pick<NewProject, 'theme_colors' | 'color' | 'theme_mode' | 'theme_intensity' | 'theme_grain'>

/** The CSS variables for a project (or none, on Home without one) in a light or dark page. */
export function themeVariables(project: Theme | null, dark: boolean, accent: string): Record<string, string> {
  const colors = project ? themeColors(project, dark).map(rgb) : [gray(0.5)]
  const [a, b, c] = colors
  const stops: Rgb[] = c ? [a!, b!, c] : b ? [a!, mix(a!, b, 0.5), b] : [a!, a!, a!]
  const intensity = project ? project.theme_intensity / 100 : 0
  const mode = project?.theme_mode ?? 'auto'
  const sideDark = mode === 'auto' ? dark : mode === 'dark'

  const base = gray(sideDark ? 0.13 : 0.965)
  const strength = project ? (0.25 + 0.55 * intensity) * (sideDark ? 0.8 : 1) : 0
  const pageBase = gray(dark ? 0.196 : 0.925)
  const wash = intensity * (dark ? 0.55 : 0.7) * 0.22
  const page = stops.map((stop) => mix(pageBase, stop, wash))
  const gradient = (list: Rgb[]) => `linear-gradient(135deg, ${list.map(css).join(', ')})`
  const text = (isDark: boolean) => (isDark ? '#F5F5F7' : '#1D1D1F')
  return {
    '--window': gradient(stops.map((stop) => mix(base, stop, strength))),
    '--side-text': text(sideDark),
    '--side-field': sideDark ? 'rgb(255 255 255 / 0.1)' : 'rgb(0 0 0 / 0.06)',
    '--side-chosen': sideDark ? 'rgb(255 255 255 / 0.18)' : 'rgb(255 255 255 / 0.62)',
    '--page': gradient(page),
    '--page-flat': css(page[1]!),
    '--text': text(dark),
    '--lane': css(mix(page[1]!, gray(0), dark ? 0.12 : 0.035)),
    '--card': css(gray(dark ? 0.12 : 1)),
    '--border': dark ? 'rgb(255 255 255 / 0.1)' : 'rgb(0 0 0 / 0.1)',
    '--accent': token(accent, dark),
    '--grain': String(((project?.theme_grain ?? 0) / 100) * (sideDark ? 0.16 : 0.28)),
    '--scheme': dark ? 'dark' : 'light',
    '--side-scheme': sideDark ? 'dark' : 'light',
  }
}
