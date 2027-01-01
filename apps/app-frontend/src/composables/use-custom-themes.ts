import { convertFileSrc } from '@tauri-apps/api/core'
import { computed, reactive, ref, watch } from 'vue'

import {
	deleteThemeFile,
	deleteWallpaperFile,
	fetchThemeUrl,
	getThemesDir,
	importWallpaperFile,
	listThemeFiles,
	listWallpaperFiles,
	openThemesDir,
	saveThemeFile,
	type ThemeFile,
	type WallpaperFile,
} from '@/helpers/themes'

export interface ThemeMetadata {
	name: string
	author: string
	version: string
	description: string
	website?: string
	source?: string
}

export interface ParsedThemeFile extends ThemeFile {
	meta: ThemeMetadata
}

export interface OnlineThemeEntry {
	url: string
	meta: ThemeMetadata
	content: string
	error?: string
}

const ENABLED_THEMES_KEY = 'mylaris-enabled-themes'
const ONLINE_THEMES_KEY = 'mylaris-online-theme-urls'
const ONLINE_THEMES_CACHE_KEY = 'mylaris-online-theme-cache'
const ONLINE_THEMES_CACHE_MAX_BYTES = 512 * 1024
const QUICK_CSS_KEY = 'mylaris-quick-css'
const ACCENT_OVERRIDE_KEY = 'mylaris-accent-override'
const RADIUS_SCALE_KEY = 'mylaris-radius-scale'
const VISUAL_THEME_KEY = 'mylaris-visual-theme-config'
const WALLPAPER_CONFIG_KEY = 'mylaris-wallpaper-config'

export interface VisualThemeConfig {
	enabled: boolean
	accent: string
	bgBase: string
	surfaceRaised: string
	surfaceControl: string
	textPrimary: string
	textContrast: string
	surfaceOpacity: number
	radiusScale: number
}

export type WallpaperMode = 'none' | 'gradient' | 'file'

export interface WallpaperConfig {
	mode: WallpaperMode
	fileName: string | null
	gradientCss: string
	blurPx: number
	dimOpacity: number
	surfaceGlassOpacity: number
	saturation: number
}

export const DEFAULT_VISUAL_THEME: VisualThemeConfig = {
	enabled: false,
	accent: '#b98eff',
	bgBase: '#120f1a',
	surfaceRaised: '#1a1626',
	surfaceControl: '#262038',
	textPrimary: '#d6c8ee',
	textContrast: '#f5f0ff',
	surfaceOpacity: 1,
	radiusScale: 1,
}

export const WALLPAPER_GRADIENT_PRESETS: Array<{ id: string; labelRu: string; labelEn: string; css: string }> = [
	{
		id: 'lavender-aurora',
		labelRu: 'Лавандовое сияние',
		labelEn: 'Lavender Aurora',
		css: 'radial-gradient(circle at 18% 20%, #4c1d95 0%, #1e1633 48%, #0c0914 100%)',
	},
	{
		id: 'sakura-dusk',
		labelRu: 'Закат сакуры',
		labelEn: 'Sakura Dusk',
		css: 'linear-gradient(135deg, #2b1235 0%, #6d285c 45%, #1c1026 100%)',
	},
	{
		id: 'midnight-ocean',
		labelRu: 'Ночной океан',
		labelEn: 'Midnight Ocean',
		css: 'radial-gradient(circle at 80% 18%, #0c4a6e 0%, #111827 52%, #070b14 100%)',
	},
	{
		id: 'emerald-mist',
		labelRu: 'Изумрудный туман',
		labelEn: 'Emerald Mist',
		css: 'linear-gradient(150deg, #0b1f1a 0%, #134e4a 48%, #091311 100%)',
	},
	{
		id: 'sunset-ember',
		labelRu: 'Янтарный закат',
		labelEn: 'Sunset Ember',
		css: 'radial-gradient(circle at 25% 80%, #7c2d12 0%, #2a1228 50%, #0e0914 100%)',
	},
]

export const VISUAL_THEME_PALETTES: Array<{
	id: string
	name: string
	config: Omit<VisualThemeConfig, 'enabled'>
}> = [
	{
		id: 'pastel-purple',
		name: 'Pastel Purple',
		config: {
			accent: '#b98eff',
			bgBase: '#120f1a',
			surfaceRaised: '#1a1626',
			surfaceControl: '#262038',
			textPrimary: '#d6c8ee',
			textContrast: '#f5f0ff',
			surfaceOpacity: 0.92,
			radiusScale: 1,
		},
	},
	{
		id: 'midnight-neon',
		name: 'Midnight Neon',
		config: {
			accent: '#8b5cf6',
			bgBase: '#0b0a14',
			surfaceRaised: '#141224',
			surfaceControl: '#221e3b',
			textPrimary: '#cbd5e1',
			textContrast: '#f8fafc',
			surfaceOpacity: 0.88,
			radiusScale: 1.15,
		},
	},
	{
		id: 'sakura-glass',
		name: 'Sakura Glass',
		config: {
			accent: '#f472b6',
			bgBase: '#1a1019',
			surfaceRaised: '#261724',
			surfaceControl: '#372134',
			textPrimary: '#f1d4e5',
			textContrast: '#fff1f8',
			surfaceOpacity: 0.84,
			radiusScale: 1.35,
		},
	},
	{
		id: 'emerald-forest',
		name: 'Emerald Forest',
		config: {
			accent: '#34d399',
			bgBase: '#0c1613',
			surfaceRaised: '#13221d',
			surfaceControl: '#1d322b',
			textPrimary: '#c6e2d7',
			textContrast: '#ecfdf5',
			surfaceOpacity: 0.9,
			radiusScale: 1,
		},
	},
	{
		id: 'nord-frost',
		name: 'Nord Frost',
		config: {
			accent: '#88c0d0',
			bgBase: '#1a1f28',
			surfaceRaised: '#242b37',
			surfaceControl: '#323b4a',
			textPrimary: '#d8dee9',
			textContrast: '#eceff4',
			surfaceOpacity: 0.94,
			radiusScale: 0.85,
		},
	},
	{
		id: 'amoled-violet',
		name: 'AMOLED Violet',
		config: {
			accent: '#c084fc',
			bgBase: '#050408',
			surfaceRaised: '#0e0b14',
			surfaceControl: '#1a1424',
			textPrimary: '#d8cef0',
			textContrast: '#ffffff',
			surfaceOpacity: 0.9,
			radiusScale: 0.9,
		},
	},
]

export const DEFAULT_WALLPAPER_CONFIG: WallpaperConfig = {
	mode: 'none',
	fileName: null,
	gradientCss: WALLPAPER_GRADIENT_PRESETS[0].css,
	blurPx: 6,
	dimOpacity: 0.42,
	surfaceGlassOpacity: 0.82,
	saturation: 110,
}

function clamp(num: number, min: number, max: number): number {
	return Math.min(max, Math.max(min, num))
}

function readVisualThemeConfig(): VisualThemeConfig {
	try {
		const raw = window.localStorage.getItem(VISUAL_THEME_KEY)
		if (!raw) return { ...DEFAULT_VISUAL_THEME }
		const parsed = JSON.parse(raw) as Partial<VisualThemeConfig>
		return {
			enabled: Boolean(parsed.enabled),
			accent: typeof parsed.accent === 'string' ? parsed.accent : DEFAULT_VISUAL_THEME.accent,
			bgBase: typeof parsed.bgBase === 'string' ? parsed.bgBase : DEFAULT_VISUAL_THEME.bgBase,
			surfaceRaised:
				typeof parsed.surfaceRaised === 'string'
					? parsed.surfaceRaised
					: DEFAULT_VISUAL_THEME.surfaceRaised,
			surfaceControl:
				typeof parsed.surfaceControl === 'string'
					? parsed.surfaceControl
					: DEFAULT_VISUAL_THEME.surfaceControl,
			textPrimary:
				typeof parsed.textPrimary === 'string'
					? parsed.textPrimary
					: DEFAULT_VISUAL_THEME.textPrimary,
			textContrast:
				typeof parsed.textContrast === 'string'
					? parsed.textContrast
					: DEFAULT_VISUAL_THEME.textContrast,
			surfaceOpacity:
				typeof parsed.surfaceOpacity === 'number' && Number.isFinite(parsed.surfaceOpacity)
					? clamp(parsed.surfaceOpacity, 0.45, 1)
					: DEFAULT_VISUAL_THEME.surfaceOpacity,
			radiusScale:
				typeof parsed.radiusScale === 'number' && Number.isFinite(parsed.radiusScale)
					? clamp(parsed.radiusScale, 0.25, 1.75)
					: DEFAULT_VISUAL_THEME.radiusScale,
		}
	} catch {
		return { ...DEFAULT_VISUAL_THEME }
	}
}

function readWallpaperConfig(): WallpaperConfig {
	try {
		const raw = window.localStorage.getItem(WALLPAPER_CONFIG_KEY)
		if (!raw) return { ...DEFAULT_WALLPAPER_CONFIG }
		const parsed = JSON.parse(raw) as Partial<WallpaperConfig>
		const mode: WallpaperMode =
			parsed.mode === 'gradient' || parsed.mode === 'file' ? parsed.mode : 'none'
		return {
			mode,
			fileName: typeof parsed.fileName === 'string' ? parsed.fileName : null,
			gradientCss:
				typeof parsed.gradientCss === 'string' && parsed.gradientCss.trim()
					? parsed.gradientCss
					: DEFAULT_WALLPAPER_CONFIG.gradientCss,
			blurPx:
				typeof parsed.blurPx === 'number' && Number.isFinite(parsed.blurPx)
					? clamp(parsed.blurPx, 0, 24)
					: DEFAULT_WALLPAPER_CONFIG.blurPx,
			dimOpacity:
				typeof parsed.dimOpacity === 'number' && Number.isFinite(parsed.dimOpacity)
					? clamp(parsed.dimOpacity, 0, 0.85)
					: DEFAULT_WALLPAPER_CONFIG.dimOpacity,
			surfaceGlassOpacity:
				typeof parsed.surfaceGlassOpacity === 'number' &&
				Number.isFinite(parsed.surfaceGlassOpacity)
					? clamp(parsed.surfaceGlassOpacity, 0.55, 0.98)
					: DEFAULT_WALLPAPER_CONFIG.surfaceGlassOpacity,
			saturation:
				typeof parsed.saturation === 'number' && Number.isFinite(parsed.saturation)
					? clamp(parsed.saturation, 50, 160)
					: DEFAULT_WALLPAPER_CONFIG.saturation,
		}
	} catch {
		return { ...DEFAULT_WALLPAPER_CONFIG }
	}
}

function toRgba(hex: string, alpha: number): string {
	const rgb = hexToRgb(hex)
	if (!rgb) return hex
	const safeAlpha = clamp(alpha, 0, 1)
	if (safeAlpha >= 0.999) return hex
	return `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, ${safeAlpha.toFixed(2)})`
}

function mixHex(hexA: string, hexB: string, weightB: number): string {
	const a = hexToRgb(hexA)
	const b = hexToRgb(hexB)
	if (!a || !b) return hexA
	const w = clamp(weightB, 0, 1)
	const toByte = (v: number) => Math.round(v).toString(16).padStart(2, '0')
	const r = a.r * (1 - w) + b.r * w
	const g = a.g * (1 - w) + b.g * w
	const bl = a.b * (1 - w) + b.b * w
	return `#${toByte(r)}${toByte(g)}${toByte(bl)}`
}

export function buildVisualThemeCss(
	cfg: VisualThemeConfig,
	wallpaper: WallpaperConfig,
	meta?: { name: string; author: string; description?: string },
): string {
	const hasWallpaper = wallpaper.mode !== 'none'
	const effectiveOpacity = hasWallpaper
		? Math.min(cfg.surfaceOpacity, wallpaper.surfaceGlassOpacity)
		: cfg.surfaceOpacity

	const rules: string[] = []
	if (cfg.enabled || meta) {
		const accentRgb = hexToRgb(cfg.accent)
		const contrast = accentRgb ? getContrastText(accentRgb.r, accentRgb.g, accentRgb.b) : '#ffffff'
		const surface1 = toRgba(cfg.bgBase, hasWallpaper ? effectiveOpacity * 0.88 : effectiveOpacity)
		const surface2 = toRgba(cfg.surfaceRaised, effectiveOpacity)
		const surface3 = toRgba(
			cfg.surfaceControl,
			Math.min(1, effectiveOpacity + (hasWallpaper ? 0.06 : 0)),
		)
		const surface4 = toRgba(
			mixHex(cfg.surfaceControl, cfg.textContrast, 0.12),
			Math.min(1, effectiveOpacity + (hasWallpaper ? 0.08 : 0)),
		)
		const surface5 = toRgba(
			mixHex(cfg.surfaceControl, cfg.textContrast, 0.24),
			Math.min(1, effectiveOpacity + (hasWallpaper ? 0.1 : 0)),
		)

		rules.push(`--color-brand: ${cfg.accent} !important;`)
		if (accentRgb) {
			rules.push(`--color-brand-highlight: rgba(${accentRgb.r}, ${accentRgb.g}, ${accentRgb.b}, 0.24) !important;`)
			rules.push(`--color-brand-shadow: rgba(${accentRgb.r}, ${accentRgb.g}, ${accentRgb.b}, 0.52) !important;`)
			rules.push(
				`--loading-bar-gradient: linear-gradient(to right, ${cfg.accent} 0%, rgba(${accentRgb.r}, ${accentRgb.g}, ${accentRgb.b}, 0.72) 100%) !important;`,
			)
		}
		rules.push(`--color-accent-contrast: ${contrast} !important;`)
		rules.push(`--color-bg: ${surface1} !important;`)
		rules.push(`--color-raised-bg: ${surface2} !important;`)
		rules.push(`--color-button-bg: ${surface3} !important;`)
		rules.push(`--surface-1: ${surface1} !important;`)
		rules.push(`--surface-1-5: ${surface1} !important;`)
		rules.push(`--surface-2: ${surface2} !important;`)
		rules.push(`--surface-2-5: ${surface2} !important;`)
		rules.push(`--surface-3: ${surface3} !important;`)
		rules.push(`--surface-4: ${surface4} !important;`)
		rules.push(`--surface-5: ${surface5} !important;`)
		rules.push(`--color-base: ${cfg.textPrimary} !important;`)
		rules.push(`--color-text-default: ${cfg.textPrimary} !important;`)
		rules.push(`--color-contrast: ${cfg.textContrast} !important;`)
		rules.push(`--color-text-primary: ${cfg.textContrast} !important;`)

		const s = clamp(cfg.radiusScale, 0.25, 1.75)
		rules.push(`--radius-xs: ${(0.25 * s).toFixed(3)}rem !important;`)
		rules.push(`--radius-sm: ${(0.5 * s).toFixed(3)}rem !important;`)
		rules.push(`--radius-md: ${(0.75 * s).toFixed(3)}rem !important;`)
		rules.push(`--radius-lg: ${(1.0 * s).toFixed(3)}rem !important;`)
		rules.push(`--radius-xl: ${(1.25 * s).toFixed(3)}rem !important;`)
	} else if (hasWallpaper) {
		const g = clamp(wallpaper.surfaceGlassOpacity, 0.55, 0.98)
		rules.push(`--color-bg: rgba(18, 15, 26, ${(g * 0.85).toFixed(2)}) !important;`)
		rules.push(`--color-raised-bg: rgba(26, 22, 38, ${g.toFixed(2)}) !important;`)
		rules.push(`--surface-1: rgba(18, 15, 26, ${(g * 0.85).toFixed(2)}) !important;`)
		rules.push(`--surface-1-5: rgba(22, 18, 32, ${(g * 0.88).toFixed(2)}) !important;`)
		rules.push(`--surface-2: rgba(26, 22, 38, ${g.toFixed(2)}) !important;`)
		rules.push(`--surface-2-5: rgba(32, 27, 47, ${Math.min(1, g + 0.03).toFixed(2)}) !important;`)
		rules.push(`--surface-3: rgba(37, 31, 54, ${Math.min(1, g + 0.05).toFixed(2)}) !important;`)
	}

	const header = meta
		? `/**
 * @name ${meta.name.trim() || 'Mylaris Visual Theme'}
 * @author ${meta.author.trim() || 'Mylaris User'}
 * @version 1.0.0
 * @description ${meta.description?.trim() || 'Created with Mylaris Launcher Theme Studio.'}
 */

/* @mylaris-wallpaper ${JSON.stringify(wallpaper)} */

`
		: ''

	if (rules.length === 0) return header

	const selector =
		':root, html, html.dark-mode, html.light-mode, html.oled-mode, html.retro-mode, html.pastel-purple-mode, html.catppuccin-mocha-mode, html.dracula-mode, html.nord-mode, html.rose-pine-mode'
	const wallpaperCss = hasWallpaper
		? `\n.app-grid-layout {\n  background-color: transparent !important;\n}\n.app-viewport {\n  background-color: transparent !important;\n}\n`
		: ''

	return `${header}${selector} {\n  ${rules.join('\n  ')}\n}${wallpaperCss}`
}

function readOnlineThemeCache(): Record<string, string> {
	try {
		const raw = window.localStorage.getItem(ONLINE_THEMES_CACHE_KEY)
		if (!raw) return {}
		const parsed = JSON.parse(raw)
		if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {}
		const out: Record<string, string> = {}
		for (const [k, v] of Object.entries(parsed)) {
			if (typeof v === 'string') out[k] = v
		}
		return out
	} catch {
		return {}
	}
}

function writeOnlineThemeCache(entries: OnlineThemeEntry[]): void {
	const payload: Record<string, string> = {}
	for (const entry of entries) {
		if (!entry.error && entry.content) {
			payload[entry.url] = entry.content
		}
	}
	try {
		const serialized = JSON.stringify(payload)
		if (serialized.length <= ONLINE_THEMES_CACHE_MAX_BYTES) {
			window.localStorage.setItem(ONLINE_THEMES_CACHE_KEY, serialized)
		} else {
			window.localStorage.removeItem(ONLINE_THEMES_CACHE_KEY)
		}
	} catch {
		// storage blocked or full
	}
}

function readJsonArray(key: string): string[] {
	try {
		const raw = window.localStorage.getItem(key)
		if (!raw) return []
		const parsed = JSON.parse(raw)
		return Array.isArray(parsed)
			? parsed.filter((item): item is string => typeof item === 'string')
			: []
	} catch {
		return []
	}
}

function readString(key: string, fallback = ''): string {
	try {
		return window.localStorage.getItem(key) ?? fallback
	} catch {
		return fallback
	}
}

function readRadiusScale(): number {
	try {
		const raw = window.localStorage.getItem(RADIUS_SCALE_KEY)
		if (!raw) return 1
		const num = Number(raw)
		return Number.isFinite(num) && num >= 0 && num <= 2 ? num : 1
	} catch {
		return 1
	}
}

function writeStorage(key: string, value: string | null): void {
	try {
		if (value === null) {
			window.localStorage.removeItem(key)
		} else {
			window.localStorage.setItem(key, value)
		}
	} catch {
		// storage blocked or full
	}
}

export function parseThemeMetadata(css: string, fallbackName: string): ThemeMetadata {
	const meta: ThemeMetadata = {
		name: fallbackName.replace(/\.theme\.css$/i, '').replace(/\.css$/i, ''),
		author: 'Unknown',
		version: '1.0.0',
		description: '',
	}

	const headerMatch = css.match(/^\s*\/\*\*([\s\S]*?)\*\//)
	if (!headerMatch) return meta

	const block = headerMatch[1]
	const tagRegex = /@(name|author|version|description|website|source)\s+(.+)/gi
	let match: RegExpExecArray | null
	while ((match = tagRegex.exec(block)) !== null) {
		const tag = match[1].toLowerCase()
		const val = match[2].trim()
		if (!val) continue
		if (tag === 'name') meta.name = val
		else if (tag === 'author') meta.author = val
		else if (tag === 'version') meta.version = val
		else if (tag === 'description') meta.description = val
		else if (tag === 'website') meta.website = val
		else if (tag === 'source') meta.source = val
	}

	return meta
}

function hexToRgb(hex: string): { r: number; g: number; b: number } | null {
	const cleaned = hex.trim().replace(/^#/, '')
	if (!/^[0-9a-fA-F]{6}$/.test(cleaned)) return null
	const r = parseInt(cleaned.slice(0, 2), 16)
	const g = parseInt(cleaned.slice(2, 4), 16)
	const b = parseInt(cleaned.slice(4, 6), 16)
	return { r, g, b }
}

function getContrastText(r: number, g: number, b: number): string {
	const luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255
	return luminance > 0.62 ? '#14111d' : '#ffffff'
}

const themesDir = ref<string>('')
const localThemes = ref<ParsedThemeFile[]>([])
const enabledFiles = ref<string[]>(readJsonArray(ENABLED_THEMES_KEY))
const onlineUrls = ref<string[]>(readJsonArray(ONLINE_THEMES_KEY))
const onlineThemes = ref<OnlineThemeEntry[]>([])
const quickCss = ref<string>(readString(QUICK_CSS_KEY, ''))
const accentOverride = ref<string | null>(readString(ACCENT_OVERRIDE_KEY, '') || null)
const borderRadiusScale = ref<number>(readRadiusScale())
const visualTheme = ref<VisualThemeConfig>(readVisualThemeConfig())
const wallpaperConfig = ref<WallpaperConfig>(readWallpaperConfig())
const wallpapers = ref<WallpaperFile[]>([])
const wallpapersLoading = ref(false)
const loading = ref(false)
const onlineLoading = ref(false)
const initialized = ref(false)

const activeWallpaperFile = computed(() => {
	if (wallpaperConfig.value.mode !== 'file' || !wallpaperConfig.value.fileName) {
		return null
	}
	const found = wallpapers.value.find((w) => w.file_name === wallpaperConfig.value.fileName)
	if (!found) return null
	return {
		...found,
		assetUrl: convertFileSrc(found.file_path),
	}
})

function applyVisualEditorStyles(): void {
	const styleId = 'mylaris-visual-editor'
	let el = document.getElementById(styleId) as HTMLStyleElement | null
	const css = buildVisualThemeCss(visualTheme.value, wallpaperConfig.value)
	if (!css.trim()) {
		el?.remove()
		return
	}
	if (!el) {
		el = document.createElement('style')
		el.id = styleId
		document.head.appendChild(el)
	}
	el.textContent = css
}

function applyOverrideVariables(): void {
	const styleId = 'mylaris-custom-overrides'
	let el = document.getElementById(styleId) as HTMLStyleElement | null
	const rules: string[] = []

	if (accentOverride.value) {
		const rgb = hexToRgb(accentOverride.value)
		if (rgb) {
			const contrast = getContrastText(rgb.r, rgb.g, rgb.b)
			rules.push(`--color-brand: ${accentOverride.value} !important;`)
			rules.push(`--color-brand-highlight: rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.24) !important;`)
			rules.push(`--color-brand-shadow: rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.55) !important;`)
			rules.push(`--color-accent-contrast: ${contrast} !important;`)
			rules.push(
				`--loading-bar-gradient: linear-gradient(to right, ${accentOverride.value} 0%, rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.72) 100%) !important;`,
			)
		}
	}

	if (borderRadiusScale.value !== 1) {
		const s = borderRadiusScale.value
		rules.push(`--radius-xs: ${(0.25 * s).toFixed(3)}rem !important;`)
		rules.push(`--radius-sm: ${(0.5 * s).toFixed(3)}rem !important;`)
		rules.push(`--radius-md: ${(0.75 * s).toFixed(3)}rem !important;`)
		rules.push(`--radius-lg: ${(1.0 * s).toFixed(3)}rem !important;`)
		rules.push(`--radius-xl: ${(1.25 * s).toFixed(3)}rem !important;`)
	}

	if (rules.length === 0) {
		el?.remove()
		return
	}

	if (!el) {
		el = document.createElement('style')
		el.id = styleId
		document.head.appendChild(el)
	}
	el.textContent = `:root, html, html.dark-mode, html.light-mode, html.oled-mode, html.retro-mode, html.pastel-purple-mode, html.catppuccin-mocha-mode, html.dracula-mode, html.nord-mode, html.rose-pine-mode {\n  ${rules.join('\n  ')}\n}`
}

function applyLocalThemeStyles(): void {
	const existing = document.head.querySelectorAll<HTMLStyleElement>('style[data-mylaris-theme]')
	const enabledSet = new Set(enabledFiles.value)

	existing.forEach((node) => {
		const name = node.getAttribute('data-mylaris-theme')
		if (!name || !enabledSet.has(name)) {
			node.remove()
		}
	})

	for (const theme of localThemes.value) {
		if (!enabledSet.has(theme.file_name)) continue
		let node = document.head.querySelector<HTMLStyleElement>(
			`style[data-mylaris-theme="${CSS.escape(theme.file_name)}"]`,
		)
		if (!node) {
			node = document.createElement('style')
			node.setAttribute('data-mylaris-theme', theme.file_name)
			document.head.appendChild(node)
		}
		if (node.textContent !== theme.content) {
			node.textContent = theme.content
		}
	}
}

function applyOnlineThemeStyles(): void {
	const existing = document.head.querySelectorAll<HTMLStyleElement>(
		'style[data-mylaris-online-theme]',
	)
	const activeUrls = new Set(onlineThemes.value.filter((t) => !t.error).map((t) => t.url))

	existing.forEach((node) => {
		const url = node.getAttribute('data-mylaris-online-theme')
		if (!url || !activeUrls.has(url)) {
			node.remove()
		}
	})

	for (const entry of onlineThemes.value) {
		if (entry.error || !entry.content) continue
		let node = document.head.querySelector<HTMLStyleElement>(
			`style[data-mylaris-online-theme="${CSS.escape(entry.url)}"]`,
		)
		if (!node) {
			node = document.createElement('style')
			node.setAttribute('data-mylaris-online-theme', entry.url)
			document.head.appendChild(node)
		}
		if (node.textContent !== entry.content) {
			node.textContent = entry.content
		}
	}
}

function applyQuickCssStyle(): void {
	const styleId = 'mylaris-quick-css'
	let el = document.getElementById(styleId) as HTMLStyleElement | null
	if (!quickCss.value.trim()) {
		el?.remove()
		return
	}
	if (!el) {
		el = document.createElement('style')
		el.id = styleId
		document.head.appendChild(el)
	}
	el.textContent = quickCss.value
}

watch(
	[accentOverride, borderRadiusScale],
	() => {
		writeStorage(ACCENT_OVERRIDE_KEY, accentOverride.value)
		writeStorage(RADIUS_SCALE_KEY, String(borderRadiusScale.value))
		applyOverrideVariables()
	},
	{ immediate: true },
)

watch(
	[visualTheme, wallpaperConfig],
	() => {
		writeStorage(VISUAL_THEME_KEY, JSON.stringify(visualTheme.value))
		writeStorage(WALLPAPER_CONFIG_KEY, JSON.stringify(wallpaperConfig.value))
		applyVisualEditorStyles()
	},
	{ deep: true, immediate: true },
)

let quickCssApplyTimer: ReturnType<typeof setTimeout> | null = null
let quickCssInitialized = false

watch(
	quickCss,
	(css) => {
		if (!quickCssInitialized) {
			quickCssInitialized = true
			applyQuickCssStyle()
			return
		}
		if (quickCssApplyTimer !== null) {
			clearTimeout(quickCssApplyTimer)
		}
		quickCssApplyTimer = setTimeout(() => {
			quickCssApplyTimer = null
			writeStorage(QUICK_CSS_KEY, css)
			applyQuickCssStyle()
		}, 150)
	},
	{ immediate: true },
)

watch(
	enabledFiles,
	(files) => {
		writeStorage(ENABLED_THEMES_KEY, JSON.stringify(files))
		applyLocalThemeStyles()
	},
	{ deep: true },
)

watch(
	onlineUrls,
	(urls) => {
		writeStorage(ONLINE_THEMES_KEY, JSON.stringify(urls))
	},
	{ deep: true },
)

async function refreshLocalThemes(onlyEnabled = false): Promise<void> {
	loading.value = true
	try {
		if (onlyEnabled && enabledFiles.value.length === 0) {
			localThemes.value = []
			applyLocalThemeStyles()
			return
		}
		const requested = onlyEnabled ? [...enabledFiles.value] : undefined
		const [dir, files] = await Promise.all([
			themesDir.value ? Promise.resolve(themesDir.value) : getThemesDir(),
			listThemeFiles(requested),
		])
		themesDir.value = dir
		localThemes.value = files.map((file) => ({
			...file,
			meta: parseThemeMetadata(file.content, file.file_name),
		}))

		const existingNames = new Set(files.map((f) => f.file_name))
		if (onlyEnabled) {
			const requestedSet = new Set(requested ?? [])
			enabledFiles.value = enabledFiles.value.filter(
				(name) => !requestedSet.has(name) || existingNames.has(name),
			)
		} else {
			enabledFiles.value = enabledFiles.value.filter((name) => existingNames.has(name))
		}
		applyLocalThemeStyles()
	} finally {
		loading.value = false
	}
}

async function reloadOnlineThemes(urlsOverride?: string[]): Promise<void> {
	if (urlsOverride) {
		onlineUrls.value = urlsOverride.map((u) => u.trim()).filter((u) => u.length > 0)
	}
	const urls = onlineUrls.value
	if (urls.length === 0) {
		onlineThemes.value = []
		writeOnlineThemeCache([])
		applyOnlineThemeStyles()
		return
	}

	onlineLoading.value = true
	try {
		const results = await Promise.all(
			urls.map(async (url): Promise<OnlineThemeEntry> => {
				try {
					const content = await fetchThemeUrl(url)
					const fallbackName = url.split('/').pop() || 'Online Theme'
					return {
						url,
						content,
						meta: parseThemeMetadata(content, fallbackName),
					}
				} catch (error) {
					return {
						url,
						content: '',
						meta: {
							name: url,
							author: 'Remote',
							version: '-',
							description: '',
						},
						error: error instanceof Error ? error.message : String(error),
					}
				}
			}),
		)
		onlineThemes.value = results
		writeOnlineThemeCache(results)
		applyOnlineThemeStyles()
	} finally {
		onlineLoading.value = false
	}
}

async function initCustomThemes(): Promise<void> {
	if (initialized.value) return
	initialized.value = true
	if (onlineUrls.value.length > 0) {
		const cache = readOnlineThemeCache()
		const cachedEntries: OnlineThemeEntry[] = []
		for (const url of onlineUrls.value) {
			const content = cache[url]
			if (!content) continue
			const fallbackName = url.split('/').pop() || 'Online Theme'
			cachedEntries.push({
				url,
				content,
				meta: parseThemeMetadata(content, fallbackName),
			})
		}
		if (cachedEntries.length > 0) {
			onlineThemes.value = cachedEntries
			applyOnlineThemeStyles()
		}
	}
	try {
		await refreshLocalThemes(true)
	} catch (error) {
		console.warn('Failed to load local custom themes:', error)
	}
	try {
		await refreshWallpapers()
	} catch (error) {
		console.warn('Failed to load custom wallpapers:', error)
	}
	if (onlineUrls.value.length > 0) {
		void reloadOnlineThemes()
	}
}

async function refreshWallpapers(): Promise<void> {
	wallpapersLoading.value = true
	try {
		wallpapers.value = await listWallpaperFiles()
		if (
			wallpaperConfig.value.mode === 'file' &&
			wallpaperConfig.value.fileName &&
			!wallpapers.value.some((w) => w.file_name === wallpaperConfig.value.fileName)
		) {
			wallpaperConfig.value.mode = 'none'
			wallpaperConfig.value.fileName = null
		}
	} finally {
		wallpapersLoading.value = false
	}
}

async function importWallpaper(sourcePath: string): Promise<WallpaperFile> {
	const imported = await importWallpaperFile(sourcePath)
	await refreshWallpapers()
	wallpaperConfig.value.mode = 'file'
	wallpaperConfig.value.fileName = imported.file_name
	return imported
}

async function removeWallpaper(fileName: string): Promise<void> {
	await deleteWallpaperFile(fileName)
	if (wallpaperConfig.value.fileName === fileName) {
		wallpaperConfig.value.mode = 'none'
		wallpaperConfig.value.fileName = null
	}
	await refreshWallpapers()
}

async function exportVisualThemeToFile(name: string, author: string): Promise<string> {
	const displayName = name.trim() || 'Mylaris Visual Theme'
	const fileName = `${sanitizeFileSlug(displayName)}.theme.css`
	const content = buildVisualThemeCss(visualTheme.value, wallpaperConfig.value, {
		name: displayName,
		author: author.trim() || 'Mylaris User',
	})
	const savedName = await saveThemeFile(fileName, content)
	await refreshLocalThemes()
	if (!enabledFiles.value.includes(savedName)) {
		toggleThemeFile(savedName, true)
	}
	return savedName
}

function resetVisualTheme(): void {
	visualTheme.value = { ...DEFAULT_VISUAL_THEME }
}

function resetWallpaper(): void {
	wallpaperConfig.value = { ...DEFAULT_WALLPAPER_CONFIG }
}

function toggleThemeFile(fileName: string, enabled?: boolean): void {
	const current = new Set(enabledFiles.value)
	const nextState = enabled ?? !current.has(fileName)
	if (nextState) {
		current.add(fileName)
	} else {
		current.delete(fileName)
	}
	enabledFiles.value = [...current]
}

function sanitizeFileSlug(name: string): string {
	const slug = name
		.toLowerCase()
		.replace(/[^a-z0-9-_]+/g, '-')
		.replace(/^-+|-+$/g, '')
	return slug || 'custom-theme'
}

async function createStarterTheme(name: string, author = 'Mylaris User'): Promise<ParsedThemeFile> {
	const displayName = name.trim() || 'My Custom Theme'
	const fileName = `${sanitizeFileSlug(displayName)}.theme.css`
	const template = `/**
 * @name ${displayName}
 * @author ${author.trim() || 'Mylaris User'}
 * @version 1.0.0
 * @description Custom Vencord-style theme for Mylaris Launcher.
 */

:root,
html.dark-mode,
html.pastel-purple-mode {
  /* Primary accent */
  --color-brand: #b98eff;
  --color-brand-highlight: rgba(185, 142, 255, 0.22);
  --color-brand-shadow: rgba(168, 85, 247, 0.52);

  /* Surfaces (background -> elevated cards -> controls) */
  /* --surface-1: #120f1a; */
  /* --surface-2: #1a1626; */
  /* --surface-3: #251f36; */
  /* --surface-4: #302846; */
}
`
	const savedName = await saveThemeFile(fileName, template)
	await refreshLocalThemes()
	if (!enabledFiles.value.includes(savedName)) {
		toggleThemeFile(savedName, true)
	}
	const found = localThemes.value.find((t) => t.file_name === savedName)
	if (!found) {
		throw new Error(`Theme ${savedName} could not be reloaded after saving`)
	}
	return found
}

async function saveTheme(fileName: string, content: string): Promise<void> {
	const savedName = await saveThemeFile(fileName, content)
	await refreshLocalThemes()
	if (!enabledFiles.value.includes(savedName)) {
		toggleThemeFile(savedName, true)
	}
}

async function removeTheme(fileName: string): Promise<void> {
	await deleteThemeFile(fileName)
	enabledFiles.value = enabledFiles.value.filter((f) => f !== fileName)
	await refreshLocalThemes()
}

async function importThemeFromDisk(file: File): Promise<string> {
	const content = await file.text()
	const isThemeCss = /\.theme\.css$/i.test(file.name)
	const ext = isThemeCss ? '.theme.css' : '.css'
	const rawStem = file.name.replace(/\.theme\.css$/i, '').replace(/\.css$/i, '')
	const cleanStem = rawStem
		.replace(/[^a-zA-Z0-9._ -]/g, '-')
		.replace(/^\.+/, '')
		.replace(/^-+|-+$/g, '')
	const safeFileName = `${cleanStem || 'imported-theme'}${ext}`
	const savedName = await saveThemeFile(safeFileName, content)
	await refreshLocalThemes()
	toggleThemeFile(savedName, true)
	return savedName
}

async function openFolder(): Promise<void> {
	await openThemesDir()
}

const enabledCount = computed(() => enabledFiles.value.length)

const customThemesState = reactive({
	themesDir,
	localThemes,
	enabledFiles,
	enabledCount,
	onlineUrls,
	onlineThemes,
	quickCss,
	accentOverride,
	borderRadiusScale,
	visualTheme,
	wallpaperConfig,
	wallpapers,
	wallpapersLoading,
	activeWallpaperFile,
	loading,
	onlineLoading,
	initCustomThemes,
	refreshLocalThemes,
	refreshWallpapers,
	importWallpaper,
	removeWallpaper,
	exportVisualThemeToFile,
	resetVisualTheme,
	resetWallpaper,
	reloadOnlineThemes,
	toggleThemeFile,
	createStarterTheme,
	saveTheme,
	removeTheme,
	importThemeFromDisk,
	openFolder,
})

export function useCustomThemes() {
	return customThemesState
}
