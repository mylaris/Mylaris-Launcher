import { computed, reactive, ref, watch } from 'vue'

import {
	deleteThemeFile,
	fetchThemeUrl,
	getThemesDir,
	listThemeFiles,
	openThemesDir,
	saveThemeFile,
	type ThemeFile,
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
const loading = ref(false)
const onlineLoading = ref(false)
const initialized = ref(false)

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
	if (onlineUrls.value.length > 0) {
		void reloadOnlineThemes()
	}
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
	loading,
	onlineLoading,
	initCustomThemes,
	refreshLocalThemes,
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
