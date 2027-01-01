import { computed, reactive, ref, watch } from 'vue'

export const THEME_OPTIONS = [
	'pastel-purple',
	'dark',
	'light',
	'oled',
	'retro',
	'catppuccin-mocha',
	'dracula',
	'nord',
	'rose-pine',
	'system',
] as const
export const DARK_THEMES = [
	'pastel-purple',
	'dark',
	'oled',
	'retro',
	'catppuccin-mocha',
	'dracula',
	'nord',
	'rose-pine',
] as const

export type ColorTheme = (typeof THEME_OPTIONS)[number]
export type DarkTheme = (typeof DARK_THEMES)[number]
type Theme = Exclude<ColorTheme, 'system'>
type NativeTheme = 'light' | 'dark'

const PREFERRED_THEME_KEY = 'modrinth-theme'
const PREFERRED_DARK_THEME_KEY = 'modrinth-preferred-dark-theme'

export function isDarkTheme(theme: string): theme is DarkTheme {
	return (DARK_THEMES as readonly string[]).includes(theme)
}

const LOCKED_THEME: DarkTheme = 'oled'

function applyLockedOledClasses(): void {
	const html = document.documentElement
	for (const option of THEME_OPTIONS) {
		html.classList.remove(`${option}-mode`)
	}
	html.classList.add('dark-mode', 'oled-mode')
}

const preferred = ref<ColorTheme>(LOCKED_THEME)
const preferredDark = ref<DarkTheme>(LOCKED_THEME)
const advancedRendering = ref(true)
const syncAcrossDevices = ref(false)
const nativeThemeQuery = window.matchMedia('(prefers-color-scheme: dark)')
const native = ref<NativeTheme>(nativeThemeQuery.matches ? 'dark' : 'light')
const active = computed<Theme>(() => LOCKED_THEME)

nativeThemeQuery.addEventListener('change', (event) => {
	native.value = event.matches ? 'dark' : 'light'
})

watch(
	preferred,
	(selectedTheme) => {
		if (selectedTheme !== LOCKED_THEME) {
			preferred.value = LOCKED_THEME
			return
		}
		try {
			window.localStorage.setItem(PREFERRED_THEME_KEY, LOCKED_THEME)
		} catch {
			// storage blocked or full
		}
	},
	{ immediate: true },
)

watch(
	preferredDark,
	(selectedTheme) => {
		if (selectedTheme !== LOCKED_THEME) {
			preferredDark.value = LOCKED_THEME
			return
		}
		try {
			window.localStorage.setItem(PREFERRED_DARK_THEME_KEY, LOCKED_THEME)
		} catch {
			// storage blocked or full
		}
	},
	{ immediate: true },
)

watch(
	active,
	() => {
		applyLockedOledClasses()
	},
	{ immediate: true },
)

function applyAccountAppearance(_appearance: { auto: boolean; theme: string }): void {
	preferred.value = LOCKED_THEME
	preferredDark.value = LOCKED_THEME
}

const theme = reactive({
	preferred,
	preferredDark,
	active,
	native,
	syncAcrossDevices,
	advancedRendering,
	options: THEME_OPTIONS,
	applyAccountAppearance,
})

export function useTheme() {
	return theme
}
