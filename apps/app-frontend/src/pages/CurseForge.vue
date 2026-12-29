<script setup lang="ts">
import {
	CompassIcon,
	CurseForgeIcon,
	DownloadIcon,
	ExternalIcon,
	MoreVerticalIcon,
	PackageIcon,
	RefreshCwIcon,
	SearchIcon,
	SortAscIcon,
	SortDescIcon,
	XCircleIcon,
	XIcon,
	getLoaderIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	type ButtonMenuOption,
	Combobox,
	type ComboboxOption,
	type ContentInstallInstance,
	ContentInstallModal,
	type ContentInstallProjectInfo,
	type FilterType,
	type FilterValue,
	IconButton,
	Input,
	LoadingIndicator,
	NavTabs,
	NewModal,
	Pagination,
	ProjectCard,
	ProjectCardList,
	ProjectPageDescription,
	SearchSidebarFilter,
	TagItem,
	TeleportOverflowMenu,
	type ToolbarTab,
	ToolbarTabs,
	injectNotificationManager,
} from '@modrinth/ui'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import {
	CF_CLASS_MODPACKS,
	CF_CLASS_MODS,
	CF_CLASS_RESOURCEPACKS,
	CF_CLASS_SHADERS,
	type CfBlockedFile,
	type CfCategory,
	type CfFile,
	cfClaimBlockedFromDownloads,
	cfCreateDesktopShortcut,
	cfGetApiKeyStatus,
	cfGetCategories,
	cfGetModDescription,
	cfGetModFiles,
	cfInstallModFile,
	cfInstallModpack,
	cfInstallModToNewInstance,
	type CfKeyStatus,
	type CfMod,
	cfSearch,
} from '@/helpers/curseforge'
import { getCurseForgeCategoryIcon } from '@/helpers/curseforge-icons'
import { getInstanceIconUrl } from '@/helpers/instance'
import { instanceKeys, instanceListQueryOptions } from '@/features/instances/queries'
import { syncAllPacksAndImportCurseForge } from '@/helpers/pack-sync'
import { get_game_versions } from '@/helpers/tags'
import type { GameInstance } from '@/helpers/types'
import i18n from '@/i18n.config'
import { useRootBreadcrumb } from '@/shared/breadcrumbs'

type CfProjectType = 'modpack' | 'mod' | 'resourcepack' | 'shader'

const ALL_INSTALL_LOADERS = ['vanilla', 'fabric', 'quilt', 'neoforge', 'forge']
const CF_KNOWN_LOADERS = new Set(['fabric', 'forge', 'neoforge', 'quilt'])
const GAME_VERSION_PATTERN = /^\d+\.\d+(?:\.\d+)?$/

const route = useRoute()
const router = useRouter()
const queryClient = useQueryClient()
const { addNotification } = injectNotificationManager()

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

const messagesRu = {
	tabs: {
		modpack: 'Сборки',
		mod: 'Моды',
		resourcepack: 'Ресурспаки',
		shader: 'Шейдеры',
	},
	loaders: {
		all: 'Все загрузчики',
		fabric: 'Fabric',
		neoforge: 'NeoForge',
		forge: 'Forge',
		quilt: 'Quilt',
	},
	sorts: {
		popularity: 'Популярность',
		downloads: 'Всего скачиваний',
		updated: 'Недавно обновленные',
		released: 'Дата выхода',
		featured: 'Рекомендуемые',
		name: 'По названию',
	},
	syncPacks: 'Синхронизировать паки',
	desktopShortcut: 'Ярлык на рабочий стол',
	missingKeyTitle: 'Ключ CurseForge не встроен в сборку',
	missingKeyDesc:
		'Эта сборка была скомпилирована без переменной окружения CURSEFORGE_API_KEY. Скачайте официальный релиз Mylaris Launcher или пересоберите проект с заданным CURSEFORGE_API_KEY.',
	searchPlaceholderPrefix: 'Поиск в CurseForge:',
	sortPrefix: 'Сортировка:',
	sortOrderDesc: 'По убыванию',
	sortOrderAsc: 'По возрастанию',
	targetInstancePrefix: 'Сборка:',
	filterGameVersion: 'Версия игры',
	filterLoader: 'Загрузчик',
	filterCategories: 'Категории',
	filterShowAllVersions: 'Показать все версии',
	filterLoadingCategories: 'Загрузка категорий...',
	filterMaxVersionsHint: 'CurseForge позволяет выбрать до 4 версий одновременно.',
	filterMaxCategoriesHint: 'CurseForge позволяет выбрать до 10 категорий одновременно.',
	filterConfigureKeyHint: 'API-ключ CurseForge не задан в этой сборке.',
	clearAllFilters: 'Сбросить все фильтры',
	resetFilters: 'Сбросить фильтры',
	emptyTitle: 'Проекты по заданным фильтрам не найдены',
	emptyDesc: 'Попробуйте изменить запрос, выбрать другую версию Minecraft или сбросить фильтры.',
	noDescription: 'Описание отсутствует',
	filesBtn: 'Файлы',
	installPackBtn: 'Установить сборку',
	createInstallBtn: 'Создать и установить',
	installBtn: 'Установить',
	totalProjectsLabel: 'Найдено проектов:',
	modalDefaultTitle: 'Проект CurseForge',
	tabFiles: 'Файлы и версии',
	tabDescription: 'Описание',
	openOnCfBtn: 'Открыть на CurseForge',
	newInstanceNameLabel: 'Имя нового инстанса:',
	loadingFiles: 'Загружаем список файлов...',
	noFiles: 'Подходящие файлы под выбранные фильтры не найдены.',
	manualOnly: 'Только ручное скачивание',
	loadingDescription: 'Загружаем описание проекта...',
	blockedTitle: 'Требуется ручная загрузка',
	blockedHeader: 'Автор ограничил загрузку через сторонние лаунчеры',
	downloadBtn: 'Скачать',
	closeBtn: 'Закрыть',
	releaseTypes: {
		release: 'Релиз',
		beta: 'Бета',
		alpha: 'Альфа',
	},
	sizes: {
		mb: 'МБ',
		kb: 'КБ',
		b: 'Б',
	},
	notifKeyErrorTitle: 'Ошибка проверки статуса CurseForge API',
	notifSearchErrorTitle: 'Ошибка поиска CurseForge',
	notifFilesErrorTitle: 'Ошибка загрузки списка файлов',
	notifInstallErrorTitle: 'Ошибка установки из CurseForge',
	notifNoMatchingFilesTitle: 'Подходящие файлы не найдены',
	notifNoMatchingFilesText: 'Откройте «Файлы» или сбросьте фильтры.',
	notifPackInstalledTitle: 'Сборка установлена',
	notifModNewInstanceTitle: 'Инстанс создан и контент установлен',
	notifModInstalledTitle: 'Файл установлен',
	notifSyncDoneTitle: 'Паки синхронизированы',
	notifSyncErrorTitle: 'Ошибка синхронизации паков',
	notifShortcutDoneTitle: 'Ярлык создан на рабочем столе',
	notifShortcutErrorTitle: 'Не удалось создать ярлык',
	blockedOpenAllBtn: 'Открыть все в браузере и ждать загрузки',
	blockedScanNowBtn: 'Проверить Downloads сейчас',
	blockedWatchActive:
		'Отслеживаем папку Загрузки (Downloads)... Как только браузер скачает файл, лаунчер проверит SHA1, перенесет его в инстанс и удалит временную копию из Загрузок.',
	blockedClaimDoneTitle: 'Файл перехвачен из Downloads',
	blockedAllClaimedTitle: 'Все заблокированные файлы установлены',
	blockedAllClaimedText: 'Файлы перенесены в инстанс и очищены из папки Загрузки.',
	unknownError: 'Неизвестная ошибка',
}

const messagesEn = {
	tabs: {
		modpack: 'Modpacks',
		mod: 'Mods',
		resourcepack: 'Resource Packs',
		shader: 'Shaders',
	},
	loaders: {
		all: 'All Loaders',
		fabric: 'Fabric',
		neoforge: 'NeoForge',
		forge: 'Forge',
		quilt: 'Quilt',
	},
	sorts: {
		popularity: 'Popularity',
		downloads: 'Total Downloads',
		updated: 'Last Updated',
		released: 'Release Date',
		featured: 'Featured',
		name: 'Name',
	},
	syncPacks: 'Sync Packs',
	desktopShortcut: 'Desktop Shortcut',
	missingKeyTitle: 'CurseForge API key is missing in this build',
	missingKeyDesc:
		'This build was compiled without CURSEFORGE_API_KEY. Download an official Mylaris Launcher release or rebuild with CURSEFORGE_API_KEY set.',
	searchPlaceholderPrefix: 'Search CurseForge',
	sortPrefix: 'Sort:',
	sortOrderDesc: 'Descending',
	sortOrderAsc: 'Ascending',
	targetInstancePrefix: 'Instance:',
	filterGameVersion: 'Game version',
	filterLoader: 'Loader',
	filterCategories: 'Categories',
	filterShowAllVersions: 'Show all versions',
	filterLoadingCategories: 'Loading categories...',
	filterMaxVersionsHint: 'CurseForge allows up to 4 versions at once.',
	filterMaxCategoriesHint: 'CurseForge allows up to 10 categories at once.',
	filterConfigureKeyHint: 'CurseForge API key is not configured in this build.',
	clearAllFilters: 'Clear all filters',
	resetFilters: 'Reset filters',
	emptyTitle: 'No CurseForge projects matched your filters',
	emptyDesc: 'Try changing the search query, selecting a different Minecraft version, or resetting filters.',
	noDescription: 'No description provided',
	filesBtn: 'Files',
	installPackBtn: 'Install Modpack',
	createInstallBtn: 'Create & Install',
	installBtn: 'Install',
	totalProjectsLabel: 'Projects found:',
	modalDefaultTitle: 'CurseForge Project',
	tabFiles: 'Files & Versions',
	tabDescription: 'Description',
	openOnCfBtn: 'View on CurseForge',
	newInstanceNameLabel: 'New instance name:',
	loadingFiles: 'Loading files...',
	noFiles: 'No files matched your active filters.',
	manualOnly: 'Manual download only',
	loadingDescription: 'Loading description...',
	blockedTitle: 'Manual Download Required',
	blockedHeader: 'Author disabled third-party launcher downloads',
	downloadBtn: 'Download',
	closeBtn: 'Close',
	releaseTypes: {
		release: 'Release',
		beta: 'Beta',
		alpha: 'Alpha',
	},
	sizes: {
		mb: 'MB',
		kb: 'KB',
		b: 'B',
	},
	notifKeyErrorTitle: 'Failed to check CurseForge API status',
	notifSearchErrorTitle: 'CurseForge search error',
	notifFilesErrorTitle: 'Could not load project files',
	notifInstallErrorTitle: 'CurseForge install failed',
	notifNoMatchingFilesTitle: 'No matching files found',
	notifNoMatchingFilesText: 'Open Files or reset filters.',
	notifPackInstalledTitle: 'Modpack installed',
	notifModNewInstanceTitle: 'Instance created & content installed',
	notifModInstalledTitle: 'Content installed',
	notifSyncDoneTitle: 'Packs synchronized',
	notifSyncErrorTitle: 'Failed to sync packs',
	notifShortcutDoneTitle: 'Desktop shortcut created',
	notifShortcutErrorTitle: 'Failed to create shortcut',
	blockedOpenAllBtn: 'Open all in browser & wait for downloads',
	blockedScanNowBtn: 'Check Downloads now',
	blockedWatchActive:
		'Watching system Downloads folder... Once downloaded by your browser, files are verified by SHA1, moved to the instance, and cleaned from Downloads.',
	blockedClaimDoneTitle: 'Captured file from Downloads',
	blockedAllClaimedTitle: 'All blocked files installed',
	blockedAllClaimedText: 'Moved files into the instance and removed temporary downloads.',
	unknownError: 'Unknown error',
}

const m = computed(() => (isRu.value ? messagesRu : messagesEn))

const projectTabs = computed(() => [
	{ id: 'modpack' as CfProjectType, label: m.value.tabs.modpack, classId: CF_CLASS_MODPACKS },
	{ id: 'mod' as CfProjectType, label: m.value.tabs.mod, classId: CF_CLASS_MODS },
	{
		id: 'resourcepack' as CfProjectType,
		label: m.value.tabs.resourcepack,
		classId: CF_CLASS_RESOURCEPACKS,
	},
	{ id: 'shader' as CfProjectType, label: m.value.tabs.shader, classId: CF_CLASS_SHADERS },
])

const sourceNavLinks = computed(() => [
	{ label: 'Modrinth', href: '#modrinth', icon: CompassIcon },
	{ label: 'CurseForge', href: '#curseforge', icon: CurseForgeIcon },
])

const FALLBACK_GAME_VERSIONS = [
	'1.21.4',
	'1.21.1',
	'1.20.6',
	'1.20.4',
	'1.20.1',
	'1.19.4',
	'1.19.2',
	'1.18.2',
	'1.16.5',
	'1.12.2',
]

const MAX_CF_GAME_VERSIONS = 4
const MAX_CF_CATEGORIES = 10

const CF_LOADER_MAP: Record<string, number> = {
	forge: 1,
	fabric: 4,
	quilt: 5,
	neoforge: 6,
}

function normalizeType(param: unknown): CfProjectType {
	const value = String(param ?? '')
	if (value === 'mod' || value === 'resourcepack' || value === 'shader') return value
	return 'modpack'
}

const currentType = ref<CfProjectType>(normalizeType(route.params.projectType))
const sidebarReady = ref(false)
const curseforgeRouteActive = computed(() => route.path.startsWith('/curseforge'))

const activeTabLabel = computed(
	() => projectTabs.value.find((tab) => tab.id === currentType.value)?.label ?? m.value.tabs.mod,
)

const categoryToolbarTabs = computed<ToolbarTab<CfProjectType>[]>(() =>
	projectTabs.value.map((tab) => ({
		value: tab.id,
		label: tab.label,
	})),
)

const selectedCategoryTab = computed<CfProjectType>({
	get: () => currentType.value,
	set: (value) => {
		if (value !== currentType.value) {
			switchType(value)
		}
	},
})

const headerMoreActions = computed<ButtonMenuOption[]>(() => [
	{
		id: 'sync-packs',
		label: m.value.syncPacks,
		icon: RefreshCwIcon,
		disabled: syncingPacks.value,
		action: () => void handleSyncPacks(),
	},
	{
		id: 'desktop-shortcut',
		label: m.value.desktopShortcut,
		icon: ExternalIcon,
		disabled: creatingShortcut.value,
		action: () => void handleCreateShortcut(),
	},
])

useRootBreadcrumb({
	slot: 'browse',
	id: () => `curseforge:${currentType.value}`,
	label: () => `CurseForge — ${activeTabLabel.value}`,
	to: () => route.fullPath,
	visual: { type: 'icon', component: CurseForgeIcon },
})

const currentClassId = computed(
	() => projectTabs.value.find((tab) => tab.id === currentType.value)?.classId ?? CF_CLASS_MODS,
)

const keyStatus = ref<CfKeyStatus>({ configured: false, source: 'none', maskedKey: null })

const searchQuery = ref('')
const selectedFilters = ref<FilterValue[]>([])
const toggledGroups = ref<string[]>([])
const selectedSort = ref(2)
const selectedSortOrder = ref<'desc' | 'asc'>('desc')
const pageIndex = ref(0)
const pageSize = 20
const totalCount = ref(0)

const gameVersionEntries = ref<{ version: string; version_type: string }[]>(
	FALLBACK_GAME_VERSIONS.map((version) => ({ version, version_type: 'release' })),
)
const categoriesByClass = ref<Record<number, CfCategory[]>>({})
const loadingCategories = ref(false)

const loadingResults = ref(false)
const results = ref<CfMod[]>([])

const instances = ref<GameInstance[]>([])
const syncingPacks = ref(false)
const creatingShortcut = ref(false)

const installingModId = ref<number | null>(null)
const installingFileId = ref<number | null>(null)

const installModalRef = ref<InstanceType<typeof ContentInstallModal> | null>(null)
const installModalMod = ref<CfMod | null>(null)
const installModalSpecificFile = ref<CfFile | null>(null)
const installModalFiles = ref<CfFile[]>([])
const installModalInstances = ref<ContentInstallInstance[]>([])
const installModalCompatibleLoaders = ref<string[]>([])
const installModalGameVersions = ref<string[]>([])
const installModalReleaseGameVersions = ref<Set<string>>(new Set())
const installModalLoading = ref(false)
const installModalDefaultTab = ref<'existing' | 'new'>('existing')
const installModalPreferredLoader = ref<string | null>(null)
const installModalPreferredGameVersion = ref<string | null>(null)
const installModalProjectInfo = ref<ContentInstallProjectInfo | null>(null)
let installModalRequestSeq = 0

const detailModalRef = ref<InstanceType<typeof NewModal> | null>(null)
const activeMod = ref<CfMod | null>(null)
const detailTab = ref<'files' | 'description'>('files')
const modDescription = ref('')
const modFiles = ref<CfFile[]>([])
const loadingFiles = ref(false)
const loadingDescription = ref(false)
const customInstanceName = ref('')

const blockedModalRef = ref<InstanceType<typeof NewModal> | null>(null)
const blockedFiles = ref<CfBlockedFile[]>([])
const blockedSummary = ref('')
const blockedTargetInstanceId = ref('')
const pendingModpackNavigateId = ref<string | null>(null)
const downloadsWatchTimer = ref<ReturnType<typeof setInterval> | null>(null)
const claimingDownloads = ref(false)

const MAX_CURSEFORGE_OFFSET_TOTAL = 10000

const selectedGameVersions = computed(() =>
	selectedFilters.value.filter((f) => f.type === 'game_version').map((f) => f.option),
)

const selectedLoaders = computed(() =>
	selectedFilters.value
		.filter((f) => f.type === 'loader')
		.map((f) => CF_LOADER_MAP[f.option] ?? Number(f.option))
		.filter((n) => Number.isFinite(n) && n > 0),
)

const selectedCategoryIds = computed(() =>
	selectedFilters.value
		.filter((f) => f.type === 'category')
		.map((f) => Number(f.option))
		.filter((n) => Number.isFinite(n) && n > 0),
)

const singleGameVersionFilter = computed(() =>
	selectedGameVersions.value.length === 1 ? selectedGameVersions.value[0] : null,
)

const singleLoaderFilter = computed(() =>
	(currentType.value === 'mod' || currentType.value === 'modpack') &&
	selectedLoaders.value.length === 1
		? selectedLoaders.value[0]
		: null,
)

const activeCategories = computed(() => categoriesByClass.value[currentClassId.value] ?? [])

const categoryNameMap = computed(() => {
	const map = new Map<string, string>()
	for (const cat of activeCategories.value) {
		map.set(String(cat.id), cat.name)
	}
	return map
})

const sidebarFilterTypes = computed<FilterType[]>(() => {
	const knownVersions = new Set(gameVersionEntries.value.map((entry) => entry.version))
	const versionOptions = [
		...gameVersionEntries.value.map((entry) => ({
			id: entry.version,
			formatted_name: entry.version,
			method: 'or' as const,
			value: entry.version,
			toggle_group: entry.version_type !== 'release' ? 'all_versions' : undefined,
		})),
		...selectedGameVersions.value
			.filter((ver) => !knownVersions.has(ver))
			.map((ver) => ({
				id: ver,
				formatted_name: ver,
				method: 'or' as const,
				value: ver,
			})),
	]

	const filters: FilterType[] = [
		{
			id: 'game_version',
			formatted_name: m.value.filterGameVersion,
			options: versionOptions,
			supported_project_types: ['mod', 'modpack', 'resourcepack', 'shader'],
			query_param: 'v',
			supports: ['include'],
			display: 'scrollable',
			searchable: true,
			toggle_groups: [
				{
					id: 'all_versions',
					formatted_name: m.value.filterShowAllVersions,
				},
			],
		},
	]

	if (currentType.value === 'mod' || currentType.value === 'modpack') {
		filters.push({
			id: 'loader',
			formatted_name: m.value.filterLoader,
			options: [
				{
					id: 'fabric',
					formatted_name: m.value.loaders.fabric,
					icon: getLoaderIcon('fabric'),
					method: 'or',
					value: '4',
				},
				{
					id: 'neoforge',
					formatted_name: m.value.loaders.neoforge,
					icon: getLoaderIcon('neoforge'),
					method: 'or',
					value: '6',
				},
				{
					id: 'forge',
					formatted_name: m.value.loaders.forge,
					icon: getLoaderIcon('forge'),
					method: 'or',
					value: '1',
				},
				{
					id: 'quilt',
					formatted_name: m.value.loaders.quilt,
					icon: getLoaderIcon('quilt'),
					method: 'or',
					value: '5',
				},
			],
			supported_project_types: ['mod', 'modpack'],
			query_param: 'l',
			supports: ['include'],
			display: 'all',
			searchable: false,
		})
	}

	if (activeCategories.value.length > 0) {
		filters.push({
			id: 'category',
			formatted_name: m.value.filterCategories,
			options: activeCategories.value.map((cat) => ({
				id: String(cat.id),
				formatted_name: cat.name,
				icon: getCurseForgeCategoryIcon(cat),
				method: 'and' as const,
				value: String(cat.id),
			})),
			supported_project_types: ['mod', 'modpack', 'resourcepack', 'shader'],
			query_param: 'c',
			supports: ['include'],
			display: activeCategories.value.length > 8 ? 'scrollable' : 'all',
			searchable: activeCategories.value.length > 8,
		})
	}

	return filters
})

const activeFilterChips = computed(() =>
	selectedFilters.value.map((filter) => {
		let label = filter.option
		if (filter.type === 'game_version') {
			label = `MC ${filter.option}`
		} else if (filter.type === 'loader') {
			const loaders = m.value.loaders as Record<string, string>
			label = loaders[filter.option] ?? filter.option
		} else if (filter.type === 'category') {
			label = categoryNameMap.value.get(filter.option) ?? filter.option
		}
		return {
			type: filter.type,
			option: filter.option,
			label,
		}
	}),
)

const sortComboboxOptions = computed<ComboboxOption<number>[]>(() => [
	{ value: 2, label: m.value.sorts.popularity },
	{ value: 6, label: m.value.sorts.downloads },
	{ value: 3, label: m.value.sorts.updated },
	{ value: 11, label: m.value.sorts.released },
	{ value: 1, label: m.value.sorts.featured },
	{ value: 4, label: m.value.sorts.name },
])

const lockedInstanceId = computed(() => (typeof route.query.i === 'string' ? route.query.i : ''))

const lockedInstance = computed(
	() =>
		(lockedInstanceId.value
			? instances.value.find((inst) => inst.id === lockedInstanceId.value)
			: null) ?? null,
)

const totalPages = computed(() =>
	Math.max(1, Math.min(Math.floor(MAX_CURSEFORGE_OFFSET_TOTAL / pageSize), Math.ceil(totalCount.value / pageSize))),
)

const hasActiveFilters = computed(
	() =>
		Boolean(searchQuery.value.trim()) ||
		selectedFilters.value.length > 0 ||
		selectedSort.value !== 2 ||
		selectedSortOrder.value !== 'desc',
)

const installButtonLabel = computed(() =>
	currentType.value === 'modpack' ? m.value.installPackBtn : m.value.installBtn,
)

function clearLockedInstance() {
	const nextQuery = { ...route.query }
	delete nextQuery.i
	void router.replace({ query: nextQuery })
}

async function ensureCategoriesForClass(classId: number) {
	if (!keyStatus.value.configured || categoriesByClass.value[classId]) return
	loadingCategories.value = true
	try {
		const list = await cfGetCategories(classId)
		categoriesByClass.value = {
			...categoriesByClass.value,
			[classId]: list,
		}
	} catch {
		// Errors triggered by revoked keys are surfaced and handled by runSearch.
	} finally {
		loadingCategories.value = false
	}
}

function clampFilterSelections(filters: FilterValue[]): FilterValue[] | null {
	const gv = filters.filter((f) => f.type === 'game_version')
	const cats = filters.filter((f) => f.type === 'category')
	if (gv.length <= MAX_CF_GAME_VERSIONS && cats.length <= MAX_CF_CATEGORIES) {
		return null
	}
	const keptGv = new Set(gv.slice(-MAX_CF_GAME_VERSIONS).map((f) => f.option))
	const keptCats = new Set(cats.slice(-MAX_CF_CATEGORIES).map((f) => f.option))
	return filters.filter((f) => {
		if (f.type === 'game_version') return keptGv.has(f.option)
		if (f.type === 'category') return keptCats.has(f.option)
		return true
	})
}

let suppressFilterWatch = false

function updateFiltersQuietly(mutator: (current: FilterValue[]) => FilterValue[]) {
	suppressFilterWatch = true
	selectedFilters.value = mutator(selectedFilters.value)
	void nextTick(() => {
		suppressFilterWatch = false
	})
}

watch(
	() => route.params.projectType,
	(next) => {
		const normalized = normalizeType(next)
		if (normalized !== currentType.value) {
			currentType.value = normalized
			pageIndex.value = 0
			updateFiltersQuietly((filters) =>
				filters.filter((f) => {
					if (f.type === 'category') return false
					if (
						f.type === 'loader' &&
						normalized !== 'mod' &&
						normalized !== 'modpack'
					) {
						return false
					}
					return true
				}),
			)
			if (keyStatus.value.configured) {
				void ensureCategoriesForClass(currentClassId.value)
				void runSearch()
			}
		}
	},
)

function errorMessageOf(error: unknown): string {
	let raw = ''
	if (error instanceof Error) raw = error.message
	else if (typeof error === 'string') raw = error
	else {
		try {
			raw = JSON.stringify(error)
		} catch {
			return m.value.unknownError
		}
	}
	return raw.replace(/^invalid input:\s*/i, '').trim() || m.value.unknownError
}

function reportCfError(title: string, error: unknown) {
	addNotification({
		title,
		text: errorMessageOf(error),
		type: 'error',
	})
}

function isAuthError(error: unknown): boolean {
	const msg = errorMessageOf(error).toLowerCase()
	return (
		msg.includes('403') ||
		msg.includes('401') ||
		msg.includes('недействителен') ||
		msg.includes('отозван') ||
		msg.includes('api key') ||
		msg.includes('api-ключ')
	)
}

let searchRequestSeq = 0
let searchDebounceTimer: ReturnType<typeof setTimeout> | null = null
let filterDebounceTimer: ReturnType<typeof setTimeout> | null = null
let lastDispatchedQuery = ''

function cancelSearchDebounce() {
	if (searchDebounceTimer !== null) {
		clearTimeout(searchDebounceTimer)
		searchDebounceTimer = null
	}
	if (filterDebounceTimer !== null) {
		clearTimeout(filterDebounceTimer)
		filterDebounceTimer = null
	}
}

watch(searchQuery, (nextVal) => {
	if (!keyStatus.value.configured) return
	if (nextVal.trim() === lastDispatchedQuery) return
	cancelSearchDebounce()
	searchDebounceTimer = setTimeout(() => {
		triggerNewSearch()
	}, 350)
})

watch(
	selectedFilters,
	(nextFilters) => {
		if (suppressFilterWatch) return
		const clamped = clampFilterSelections(nextFilters)
		if (clamped) {
			updateFiltersQuietly(() => clamped)
		}
		if (!keyStatus.value.configured) return
		if (filterDebounceTimer !== null) {
			clearTimeout(filterDebounceTimer)
		}
		filterDebounceTimer = setTimeout(() => {
			triggerNewSearch()
		}, 120)
	},
	{ deep: true },
)

function handleSortChange(nextSortField: number) {
	selectedSort.value = nextSortField
	selectedSortOrder.value = nextSortField === 4 ? 'asc' : 'desc'
	triggerNewSearch()
}

function toggleSortOrder() {
	selectedSortOrder.value = selectedSortOrder.value === 'desc' ? 'asc' : 'desc'
	triggerNewSearch()
}

function removeSidebarFilter(chip: { type: string; option: string }) {
	updateFiltersQuietly((filters) =>
		filters.filter((f) => !(f.type === chip.type && f.option === chip.option)),
	)
	triggerNewSearch()
}

function clearSidebarFilters() {
	updateFiltersQuietly(() => [])
	triggerNewSearch()
}

async function refreshInstancesList(force = false) {
	if (force) {
		await queryClient.invalidateQueries({ queryKey: instanceKeys.list() })
	}
	const list = await queryClient.fetchQuery(instanceListQueryOptions())
	instances.value = list
}

async function loadKeyStatusAndInstances() {
	try {
		const [status] = await Promise.all([cfGetApiKeyStatus(), refreshInstancesList()])
		keyStatus.value = status
		if (!status.configured) {
			results.value = []
			totalCount.value = 0
		}
	} catch (error) {
		reportCfError(m.value.notifKeyErrorTitle, error)
	}
}

async function runSearch() {
	if (!keyStatus.value.configured) {
		results.value = []
		totalCount.value = 0
		return
	}

	const seq = ++searchRequestSeq
	const queryTrimmed = searchQuery.value.trim()
	lastDispatchedQuery = queryTrimmed
	loadingResults.value = true
	try {
		const gameVersionsFilter = selectedGameVersions.value
		const loadersFilter =
			currentType.value === 'mod' || currentType.value === 'modpack'
				? selectedLoaders.value
				: []
		const categoriesFilter = selectedCategoryIds.value

		const searchParams = {
			query: queryTrimmed || null,
			classId: currentClassId.value,
			gameVersions: gameVersionsFilter.length > 0 ? gameVersionsFilter : null,
			modLoaderTypes: loadersFilter.length > 0 ? loadersFilter : null,
			categoryIds: categoriesFilter.length > 0 ? categoriesFilter : null,
			sortField: selectedSort.value,
			sortOrder: selectedSortOrder.value,
			index: pageIndex.value * pageSize,
			pageSize,
		}
		const response = await queryClient.fetchQuery({
			queryKey: ['cf-search', searchParams],
			queryFn: () => cfSearch(searchParams),
			staleTime: 60_000,
		})
		if (seq !== searchRequestSeq) return
		results.value = response.data
		totalCount.value = response.pagination.totalCount
	} catch (error) {
		if (seq !== searchRequestSeq) return
		reportCfError(m.value.notifSearchErrorTitle, error)
		if (isAuthError(error)) {
			await loadKeyStatusAndInstances()
		}
	} finally {
		if (seq === searchRequestSeq) {
			loadingResults.value = false
		}
	}
}

async function handleSyncPacks() {
	if (syncingPacks.value) return
	syncingPacks.value = true
	try {
		const { syncedCount, importedCount } = await syncAllPacksAndImportCurseForge()
		await refreshInstancesList(true)

		const summary = isRu.value
			? importedCount > 0
				? `Обновлено сборок: ${syncedCount}, импортировано из CurseForge: ${importedCount}.`
				: `Проверены и синхронизированы файлы в ${syncedCount} сборках.`
			: importedCount > 0
				? `Synced ${syncedCount} instance(s) and imported ${importedCount} from CurseForge App.`
				: `Verified and synced content across ${syncedCount} instance(s).`

		addNotification({
			title: m.value.notifSyncDoneTitle,
			text: summary,
			type: 'success',
		})
	} catch (error) {
		reportCfError(m.value.notifSyncErrorTitle, error)
	} finally {
		syncingPacks.value = false
	}
}

async function handleCreateShortcut() {
	if (creatingShortcut.value) return
	creatingShortcut.value = true
	try {
		const path = await cfCreateDesktopShortcut()
		addNotification({
			title: m.value.notifShortcutDoneTitle,
			text: path || 'Mylaris Launcher.lnk',
			type: 'success',
		})
	} catch (error) {
		reportCfError(m.value.notifShortcutErrorTitle, error)
	} finally {
		creatingShortcut.value = false
	}
}

onMounted(async () => {
	await nextTick()
	sidebarReady.value = true

	void get_game_versions()
		.then((versions) => {
			if (Array.isArray(versions) && versions.length > 0) {
				gameVersionEntries.value = versions
			}
		})
		.catch(() => {
			// Fallback version list already populated.
		})

	await loadKeyStatusAndInstances()
	if (keyStatus.value.configured) {
		void ensureCategoriesForClass(currentClassId.value)
		await runSearch()
	}
})

onBeforeUnmount(() => {
	cancelSearchDebounce()
	stopDownloadsWatcher()
})

function switchType(type: CfProjectType) {
	const queryInstance =
		typeof route.query.i === 'string' && route.query.i ? route.query.i : undefined
	void router.push({
		path: `/curseforge/${type}`,
		query: queryInstance ? { i: queryInstance } : undefined,
	})
}

function handleSourceTabClick(index: number) {
	if (index === 0) {
		switchToModrinth()
	}
}

function switchToModrinth() {
	const queryInstance =
		typeof route.query.i === 'string' && route.query.i ? route.query.i : undefined
	void router.push({
		path: `/browse/${currentType.value}`,
		query: queryInstance ? { i: queryInstance } : undefined,
	})
}

function triggerNewSearch() {
	cancelSearchDebounce()
	pageIndex.value = 0
	void runSearch()
}

function resetQueryAndSearch() {
	searchQuery.value = ''
	triggerNewSearch()
}

function resetFilters() {
	searchQuery.value = ''
	updateFiltersQuietly(() => [])
	selectedSort.value = 2
	selectedSortOrder.value = 'desc'
	triggerNewSearch()
}

function switchPage(pageOneBased: number) {
	const nextZero = Math.max(0, Math.min(totalPages.value - 1, pageOneBased - 1))
	if (nextZero !== pageIndex.value) {
		pageIndex.value = nextZero
		void runSearch()
	}
}

function formatSize(bytes: number): string {
	if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} ${m.value.sizes.mb}`
	if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} ${m.value.sizes.kb}`
	return `${bytes} ${m.value.sizes.b}`
}

function releaseTypeLabel(releaseType: number): string {
	if (releaseType === 1) return m.value.releaseTypes.release
	if (releaseType === 2) return m.value.releaseTypes.beta
	return m.value.releaseTypes.alpha
}

function releaseTypeClass(releaseType: number): string {
	if (releaseType === 1) return 'bg-[--color-green-highlight] text-[--color-green]'
	if (releaseType === 2) return 'bg-brand-highlight text-brand'
	return 'bg-surface-4 text-secondary'
}

function projectCardTags(mod: CfMod): string[] {
	const tags: string[] = []
	const loaderSlugs = ['fabric', 'neoforge', 'forge', 'quilt']
	const gv = mod.latestFiles[0]?.gameVersions ?? []
	for (const entry of gv) {
		const lower = entry.trim().toLowerCase()
		if (loaderSlugs.includes(lower) && !tags.includes(lower)) {
			tags.push(lower)
		}
	}
	for (const cat of mod.categories) {
		const name = cat.name?.trim()
		if (name && !tags.includes(name)) {
			tags.push(name)
		}
	}
	return tags.slice(0, 5)
}

function openExternalPage(url: string | null | undefined) {
	if (!url) return
	void openUrl(url)
}

async function openProjectDetails(mod: CfMod) {
	activeMod.value = mod
	customInstanceName.value = mod.name
	detailTab.value = 'files'
	modDescription.value = ''
	modFiles.value = []
	detailModalRef.value?.show()

	loadingFiles.value = true
	loadingDescription.value = true
	try {
		const gameVersion = singleGameVersionFilter.value
		const modLoaderType = singleLoaderFilter.value
		const [filesRes, desc] = await Promise.all([
			queryClient.fetchQuery({
				queryKey: ['cf-mod-files', mod.id, gameVersion ?? '', modLoaderType ?? 0, 30],
				queryFn: () =>
					cfGetModFiles({
						modId: mod.id,
						gameVersion,
						modLoaderType,
						index: 0,
						pageSize: 30,
					}),
				staleTime: 5 * 60_000,
			}),
			queryClient.fetchQuery({
				queryKey: ['cf-mod-description', mod.id],
				queryFn: () => cfGetModDescription(mod.id),
				staleTime: 5 * 60_000,
			}),
		])
		modFiles.value = filesRes.data
		modDescription.value = desc
	} catch (error) {
		reportCfError(m.value.notifFilesErrorTitle, error)
		if (isAuthError(error)) {
			detailModalRef.value?.hide()
			await loadKeyStatusAndInstances()
		}
	} finally {
		loadingFiles.value = false
		loadingDescription.value = false
	}
}

function formatInstallExtra(deps: string[], mirroredCount: number): string {
	const parts: string[] = []
	if (deps.length > 0) {
		const listed = deps.slice(0, 3).join(', ')
		const suffix = deps.length > 3 ? ` +${deps.length - 3}` : ''
		parts.push(isRu.value ? `зависимости: ${listed}${suffix}` : `deps: ${listed}${suffix}`)
	}
	if (mirroredCount > 0) {
		parts.push(
			isRu.value
				? `зеркало Modrinth (SHA1): ${mirroredCount}`
				: `Modrinth SHA1 mirror: ${mirroredCount}`,
		)
	}
	return parts.length > 0 ? ` (${parts.join(' · ')})` : ''
}

function stopDownloadsWatcher() {
	if (downloadsWatchTimer.value !== null) {
		clearInterval(downloadsWatchTimer.value)
		downloadsWatchTimer.value = null
	}
}

async function checkDownloadsNow() {
	if (claimingDownloads.value || !blockedTargetInstanceId.value || blockedFiles.value.length === 0) {
		return
	}
	claimingDownloads.value = true
	try {
		const res = await cfClaimBlockedFromDownloads(
			blockedTargetInstanceId.value,
			blockedFiles.value,
		)
		if (res.claimedFileIds.length > 0) {
			const claimedSet = new Set(res.claimedFileIds)
			blockedFiles.value = blockedFiles.value.filter((f) => !claimedSet.has(f.fileId))

			if (blockedFiles.value.length === 0) {
				stopDownloadsWatcher()
				blockedModalRef.value?.hide()
				addNotification({
					title: m.value.blockedAllClaimedTitle,
					text: m.value.blockedAllClaimedText,
					type: 'success',
				})
				const nextRouteId = pendingModpackNavigateId.value
				pendingModpackNavigateId.value = null
				if (nextRouteId) {
					await router.push(`/instance/${encodeURIComponent(nextRouteId)}`)
				}
			} else {
				addNotification({
					title: m.value.blockedClaimDoneTitle,
					text: res.claimedFileNames.join(', '),
					type: 'success',
				})
			}
		}
	} catch {
		// Polling failures will retry on next tick while modal stays open.
	} finally {
		claimingDownloads.value = false
	}
}

function openBlockedFilesWorkflow(
	instanceId: string,
	files: CfBlockedFile[],
	summary: string,
	modpackNavigateId: string | null = null,
) {
	blockedTargetInstanceId.value = instanceId
	blockedFiles.value = files
	blockedSummary.value = summary
	pendingModpackNavigateId.value = modpackNavigateId
	blockedModalRef.value?.show()

	stopDownloadsWatcher()
	void checkDownloadsNow()
	downloadsWatchTimer.value = setInterval(() => {
		void checkDownloadsNow()
	}, 1500)
}

function openAllBlockedInBrowser() {
	blockedFiles.value.forEach((item, idx) => {
		setTimeout(() => {
			openExternalPage(item.downloadPageUrl)
		}, idx * 250)
	})
}

function getProjectTypeForMod(mod: CfMod): CfProjectType {
	if (mod.classId === CF_CLASS_MODPACKS) return 'modpack'
	if (mod.classId === CF_CLASS_RESOURCEPACKS) return 'resourcepack'
	if (mod.classId === CF_CLASS_SHADERS) return 'shader'
	if (mod.classId === CF_CLASS_MODS) return 'mod'
	return currentType.value
}

function extractFileLoaders(file: CfFile): string[] {
	const found: string[] = []
	for (const entry of file.gameVersions ?? []) {
		const lower = entry.trim().toLowerCase()
		if (CF_KNOWN_LOADERS.has(lower) && !found.includes(lower)) {
			found.push(lower)
		}
	}
	return found
}

function extractFileGameVersions(file: CfFile): string[] {
	const knownSet = new Set(gameVersionEntries.value.map((entry) => entry.version))
	const found: string[] = []
	for (const entry of file.gameVersions ?? []) {
		const trimmed = entry.trim()
		if ((GAME_VERSION_PATTERN.test(trimmed) || knownSet.has(trimmed)) && !found.includes(trimmed)) {
			found.push(trimmed)
		}
	}
	return found
}

function isCfFileCompatible(
	file: CfFile,
	gameVersion: string,
	loader: string,
	projectType: CfProjectType,
): boolean {
	const fileGameVersions = extractFileGameVersions(file)
	const versionMatches =
		fileGameVersions.length === 0 || (gameVersion ? fileGameVersions.includes(gameVersion) : true)
	if (!versionMatches) return false

	if (projectType !== 'mod') return true
	const fileLoaders = extractFileLoaders(file)
	return fileLoaders.length === 0 || fileLoaders.includes(loader.trim().toLowerCase())
}

function pickBestCfFile(
	files: CfFile[],
	gameVersion: string,
	loader: string,
	projectType: CfProjectType,
): CfFile | null {
	if (files.length === 0) return null
	const sorted = files.slice().sort((a, b) => {
		const releaseDiff = (a.releaseType || 3) - (b.releaseType || 3)
		if (releaseDiff !== 0) return releaseDiff
		const timeA = Date.parse(a.fileDate || '') || 0
		const timeB = Date.parse(b.fileDate || '') || 0
		return timeB - timeA
	})

	const exactMatch = sorted.find((file) =>
		isCfFileCompatible(file, gameVersion, loader, projectType),
	)
	if (exactMatch) return exactMatch

	const versionOnlyMatch = sorted.find((file) => {
		const fileGameVersions = extractFileGameVersions(file)
		return fileGameVersions.length === 0 || fileGameVersions.includes(gameVersion)
	})
	return versionOnlyMatch ?? sorted[0] ?? null
}

function extractModalCompatibility(files: CfFile[], projectType: CfProjectType) {
	let compatibleLoaders: string[]
	if (projectType === 'mod') {
		const loaderSet = new Set<string>()
		for (const file of files) {
			for (const loader of extractFileLoaders(file)) {
				loaderSet.add(loader)
			}
		}
		compatibleLoaders =
			loaderSet.size > 0
				? ALL_INSTALL_LOADERS.filter((loader) => loaderSet.has(loader))
				: ['fabric', 'neoforge', 'forge', 'quilt']
	} else {
		compatibleLoaders = [...ALL_INSTALL_LOADERS]
	}

	const versionSet = new Set<string>()
	for (const file of files) {
		for (const version of extractFileGameVersions(file)) {
			versionSet.add(version)
		}
	}

	const releases = new Set<string>()
	const orderedVersions: string[] = []
	for (const entry of gameVersionEntries.value) {
		if (versionSet.size === 0 || versionSet.has(entry.version)) {
			orderedVersions.push(entry.version)
			if (entry.version_type === 'release') {
				releases.add(entry.version)
			}
		}
	}
	for (const version of versionSet) {
		if (!orderedVersions.includes(version)) {
			orderedVersions.push(version)
		}
	}

	return {
		compatibleLoaders,
		gameVersions: orderedVersions,
		releaseGameVersions: releases,
	}
}

async function openCfInstallModal(mod: CfMod, specificFile?: CfFile) {
	const seq = ++installModalRequestSeq
	const projectType = getProjectTypeForMod(mod)

	detailModalRef.value?.hide()

	installModalMod.value = mod
	installModalSpecificFile.value = specificFile ?? null
	installModalProjectInfo.value = {
		title: mod.name,
		iconUrl: mod.logo?.thumbnailUrl || mod.logo?.url || null,
		link: '',
		owner:
			mod.authors.length > 0
				? {
						name: mod.authors.map((a) => a.name).join(', '),
						link: () => openExternalPage(mod.links?.websiteUrl),
					}
				: null,
	}

	const initialFiles = specificFile ? [specificFile] : mod.latestFiles
	const initialCompat = extractModalCompatibility(initialFiles, projectType)
	installModalFiles.value = initialFiles
	installModalCompatibleLoaders.value = initialCompat.compatibleLoaders
	installModalGameVersions.value = initialCompat.gameVersions
	installModalReleaseGameVersions.value = initialCompat.releaseGameVersions

	const selectedLoaderSlug =
		selectedFilters.value.filter((f) => f.type === 'loader').length === 1
			? selectedFilters.value.find((f) => f.type === 'loader')?.option ?? null
			: null
	installModalPreferredLoader.value =
		selectedLoaderSlug && initialCompat.compatibleLoaders.includes(selectedLoaderSlug)
			? selectedLoaderSlug
			: null
	installModalPreferredGameVersion.value =
		singleGameVersionFilter.value &&
		initialCompat.gameVersions.includes(singleGameVersionFilter.value)
			? singleGameVersionFilter.value
			: null

	installModalInstances.value = []
	installModalDefaultTab.value = 'existing'
	installModalLoading.value = true

	await nextTick()
	installModalRef.value?.show()

	try {
		const filesPromise = specificFile
			? Promise.resolve([specificFile])
			: queryClient
					.fetchQuery({
						queryKey: ['cf-mod-files', mod.id, '', 0, 50],
						queryFn: () =>
							cfGetModFiles({
								modId: mod.id,
								index: 0,
								pageSize: 50,
							}),
						staleTime: 5 * 60_000,
					})
					.then((res) => res.data)

		const [fetchedFiles] = await Promise.all([filesPromise, refreshInstancesList()])
		if (seq !== installModalRequestSeq) return

		const candidateFiles = fetchedFiles.length > 0 ? fetchedFiles : mod.latestFiles
		installModalFiles.value = candidateFiles

		const resolvedCompat = extractModalCompatibility(candidateFiles, projectType)
		installModalCompatibleLoaders.value = resolvedCompat.compatibleLoaders
		installModalGameVersions.value = resolvedCompat.gameVersions
		installModalReleaseGameVersions.value = resolvedCompat.releaseGameVersions

		if (
			selectedLoaderSlug &&
			resolvedCompat.compatibleLoaders.includes(selectedLoaderSlug)
		) {
			installModalPreferredLoader.value = selectedLoaderSlug
		}
		if (
			singleGameVersionFilter.value &&
			resolvedCompat.gameVersions.includes(singleGameVersionFilter.value)
		) {
			installModalPreferredGameVersion.value = singleGameVersionFilter.value
		}

		const nextInstances: ContentInstallInstance[] = instances.value.map((inst) => ({
			id: inst.id,
			name: inst.name,
			iconUrl: getInstanceIconUrl(inst.icon_path),
			installed: false,
			compatible: candidateFiles.some((file) =>
				isCfFileCompatible(file, inst.game_version, inst.loader, projectType),
			),
			installing: false,
		}))
		installModalInstances.value = nextInstances
		installModalDefaultTab.value = nextInstances.some((i) => i.compatible && !i.installed)
			? 'existing'
			: 'new'
	} catch (error) {
		if (seq !== installModalRequestSeq) return
		reportCfError(m.value.notifFilesErrorTitle, error)
		if (isAuthError(error)) {
			installModalRef.value?.hide()
			await loadKeyStatusAndInstances()
		}
	} finally {
		if (seq === installModalRequestSeq) {
			installModalLoading.value = false
		}
	}
}

async function handleCfModalInstallToInstance(inst: ContentInstallInstance) {
	const mod = installModalMod.value
	if (!mod) return
	const fullInst = instances.value.find((item) => item.id === inst.id)
	const storeInst = installModalInstances.value.find((item) => item.id === inst.id)
	if (!fullInst) return

	const projectType = getProjectTypeForMod(mod)
	const targetFile =
		installModalSpecificFile.value ??
		pickBestCfFile(installModalFiles.value, fullInst.game_version, fullInst.loader, projectType)
	if (!targetFile) {
		addNotification({
			title: m.value.notifNoMatchingFilesTitle,
			text: `${mod.name}: ${m.value.notifNoMatchingFilesText}`,
			type: 'warning',
		})
		return
	}

	if (storeInst) storeInst.installing = true
	try {
		const res = await cfInstallModFile(inst.id, mod.id, targetFile.id)
		const pendingBlocked = res.blockedFiles?.length
			? res.blockedFiles
			: res.blockedFile
				? [res.blockedFile]
				: []
		const extra = formatInstallExtra(res.installedDependencies, res.mirroredFromModrinth)

		if (storeInst) {
			storeInst.installed = true
			storeInst.installing = false
		}

		if (res.installedPath) {
			addNotification({
				title: m.value.notifModInstalledTitle,
				text: isRu.value
					? `${res.fileName} добавлен в "${fullInst.name}"${extra}.`
					: `Installed ${res.fileName} to "${fullInst.name}"${extra}.`,
				type: 'success',
			})
		}

		if (pendingBlocked.length > 0) {
			installModalRef.value?.hide()
			const summary = isRu.value
				? `${pendingBlocked.length} файл(ов) для "${mod.name}" требуют скачивания в браузере:`
				: `${pendingBlocked.length} file(s) for "${mod.name}" require browser download:`
			openBlockedFilesWorkflow(inst.id, pendingBlocked, summary)
		}
	} catch (error) {
		if (storeInst) storeInst.installing = false
		reportCfError(m.value.notifInstallErrorTitle, error)
		if (isAuthError(error)) {
			installModalRef.value?.hide()
			await loadKeyStatusAndInstances()
		}
	}
}

async function handleCfModalCreateAndInstall(data: {
	name: string
	iconPath: string | null
	iconPreviewUrl: string | null
	loader: string
	gameVersion: string
}) {
	const mod = installModalMod.value
	if (!mod) return

	const projectType = getProjectTypeForMod(mod)
	const targetFile =
		installModalSpecificFile.value ??
		pickBestCfFile(installModalFiles.value, data.gameVersion, data.loader, projectType)
	if (!targetFile) {
		addNotification({
			title: m.value.notifNoMatchingFilesTitle,
			text: `${mod.name}: ${m.value.notifNoMatchingFilesText}`,
			type: 'warning',
		})
		return
	}

	const cfLoaderId = projectType === 'mod' ? (CF_LOADER_MAP[data.loader] ?? null) : null
	installingModId.value = mod.id
	installingFileId.value = targetFile.id
	try {
		const res = await cfInstallModToNewInstance(
			mod.id,
			targetFile.id,
			data.name,
			data.gameVersion,
			cfLoaderId,
		)
		await refreshInstancesList(true)
		const extra = formatInstallExtra(res.installedDependencies, res.mirroredFromModrinth)

		if (res.blockedFiles.length > 0) {
			const summary = isRu.value
				? `Инстанс "${res.instanceName}" создан (установлено: ${res.installedFiles}${extra}), но ${res.blockedFiles.length} файл(ов) автор запретил скачивать напрямую:`
				: `Instance "${res.instanceName}" created (${res.installedFiles} installed${extra}), but ${res.blockedFiles.length} file(s) disabled third-party downloads:`
			openBlockedFilesWorkflow(res.instanceId, res.blockedFiles, summary)
		} else {
			addNotification({
				title: m.value.notifModNewInstanceTitle,
				text: isRu.value
					? `Создан "${res.instanceName}" и установлен "${mod.name}"${extra}.`
					: `Created "${res.instanceName}" and installed "${mod.name}"${extra}.`,
				type: 'success',
			})
		}
	} catch (error) {
		reportCfError(m.value.notifInstallErrorTitle, error)
		if (isAuthError(error)) {
			await loadKeyStatusAndInstances()
		}
	} finally {
		installingModId.value = null
		installingFileId.value = null
	}
}

function handleCfModalNavigate(inst: ContentInstallInstance) {
	installModalRef.value?.hide()
	void router.push(`/instance/${encodeURIComponent(inst.id)}`)
}

async function installModProject(mod: CfMod, specificFile?: CfFile) {
	const projectType = getProjectTypeForMod(mod)
	if (projectType !== 'modpack' && !lockedInstance.value) {
		void openCfInstallModal(mod, specificFile)
		return
	}

	let targetFileId = specificFile?.id
	if (!targetFileId) {
		try {
			const gameVersion =
				projectType === 'modpack' ? singleGameVersionFilter.value : null
			const modLoaderType =
				projectType === 'modpack' ? singleLoaderFilter.value : null
			const filesRes = await queryClient.fetchQuery({
				queryKey: ['cf-mod-files', mod.id, gameVersion ?? '', modLoaderType ?? 0, 50],
				queryFn: () =>
					cfGetModFiles({
						modId: mod.id,
						gameVersion,
						modLoaderType,
						index: 0,
						pageSize: 50,
					}),
				staleTime: 5 * 60_000,
			})
			const candidateFiles = filesRes.data.length > 0 ? filesRes.data : mod.latestFiles
			const bestFile =
				projectType === 'modpack'
					? candidateFiles[0]
					: lockedInstance.value
						? pickBestCfFile(
								candidateFiles,
								lockedInstance.value.game_version,
								lockedInstance.value.loader,
								projectType,
							)
						: candidateFiles[0]
			if (!bestFile) {
				addNotification({
					title: m.value.notifNoMatchingFilesTitle,
					text: `${mod.name}: ${m.value.notifNoMatchingFilesText}`,
					type: 'warning',
				})
				return
			}
			targetFileId = bestFile.id
		} catch (error) {
			reportCfError(m.value.notifFilesErrorTitle, error)
			if (isAuthError(error)) {
				await loadKeyStatusAndInstances()
			}
			return
		}
	}

	installingModId.value = mod.id
	installingFileId.value = targetFileId

	try {
		if (projectType === 'modpack') {
			const targetPackName = customInstanceName.value.trim() || mod.name
			detailModalRef.value?.hide()
			addNotification({
				title: isRu.value ? 'Установка сборки запущена' : 'Modpack installation started',
				text: isRu.value
					? `Загружаем "${targetPackName}". Прогресс отображается в менеджере загрузок и библиотеке.`
					: `Installing "${targetPackName}". Progress is visible in Download Manager and Library.`,
				type: 'info',
			})
			const res = await cfInstallModpack(mod.id, targetFileId, targetPackName)
			const extra = formatInstallExtra(res.installedDependencies, res.mirroredFromModrinth)
			await refreshInstancesList(true)

			if (res.blockedFiles.length > 0) {
				const summary = isRu.value
					? `Сборка "${res.instanceName}" создана (установлено файлов: ${res.installedFiles}${extra}), но ${res.blockedFiles.length} файл(ов) требуют загрузки через браузер:`
					: `Modpack "${res.instanceName}" was created with ${res.installedFiles} file(s)${extra}, but ${res.blockedFiles.length} file(s) require browser download:`
				openBlockedFilesWorkflow(res.instanceId, res.blockedFiles, summary, res.instanceId)
			} else {
				addNotification({
					title: m.value.notifPackInstalledTitle,
					text: isRu.value
						? `Создан инстанс "${res.instanceName}" (файлов: ${res.installedFiles})${extra}. Привязка к CurseForge для обновлений настроена автоматически.`
						: `Created "${res.instanceName}" with ${res.installedFiles} file(s)${extra}. Linked to CurseForge for future one-click updates.`,
					type: 'success',
				})
				if (router.currentRoute.value.path.startsWith('/curseforge')) {
					await router.push(`/instance/${encodeURIComponent(res.instanceId)}`)
				}
			}
			return
		}

		const targetInst = lockedInstance.value
		if (!targetInst) return
		const res = await cfInstallModFile(targetInst.id, mod.id, targetFileId)
		const pendingBlocked = res.blockedFiles?.length
			? res.blockedFiles
			: res.blockedFile
				? [res.blockedFile]
				: []
		const extra = formatInstallExtra(res.installedDependencies, res.mirroredFromModrinth)

		if (res.installedPath) {
			addNotification({
				title: m.value.notifModInstalledTitle,
				text: isRu.value
					? `${res.fileName} добавлен в "${targetInst.name}"${extra}.`
					: `Installed ${res.fileName} to "${targetInst.name}"${extra}.`,
				type: 'success',
			})
		}

		if (pendingBlocked.length > 0) {
			detailModalRef.value?.hide()
			const summary = isRu.value
				? `${pendingBlocked.length} файл(ов) для "${mod.name}" требуют скачивания в браузере:`
				: `${pendingBlocked.length} file(s) for "${mod.name}" require browser download:`
			openBlockedFilesWorkflow(targetInst.id, pendingBlocked, summary)
		}
	} catch (error) {
		reportCfError(m.value.notifInstallErrorTitle, error)
		if (isAuthError(error)) {
			await loadKeyStatusAndInstances()
		}
	} finally {
		installingModId.value = null
		installingFileId.value = null
	}
}
</script>

<template>
	<div class="flex flex-col gap-4 p-6">
		<!-- Source Switcher & Utility Actions (matches Modrinth Browse) -->
		<div class="flex flex-col gap-3">
			<div class="flex items-center justify-between gap-3">
				<NavTabs
					mode="local"
					:active-index="1"
					:links="sourceNavLinks"
					@tab-click="handleSourceTabClick"
				/>

				<div class="flex items-center gap-2 shrink-0">
					<TeleportOverflowMenu
						type="quiet"
						:label="isRu ? 'Дополнительные действия' : 'More actions'"
						:tooltip="isRu ? 'Дополнительные действия' : 'More actions'"
						:options="headerMoreActions"
					>
						<MoreVerticalIcon />
					</TeleportOverflowMenu>
				</div>
			</div>

			<div class="flex flex-wrap items-center justify-between gap-2">
				<ToolbarTabs
					v-model="selectedCategoryTab"
					:tabs="categoryToolbarTabs"
					:label="isRu ? 'Категории CurseForge' : 'CurseForge categories'"
				/>
			</div>
		</div>

		<!-- Missing build-time API key warning (only shown in custom source builds without CURSEFORGE_API_KEY) -->
		<Admonition
			v-if="!keyStatus.configured"
			type="warning"
			:header="m.missingKeyTitle"
		>
			{{ m.missingKeyDesc }}
		</Admonition>

		<!-- Native Search Bar (matches BrowsePageLayout) -->
		<Input
			v-model="searchQuery"
			:icon="SearchIcon"
			type="text"
			autocomplete="off"
			:placeholder="`${m.searchPlaceholderPrefix} (${activeTabLabel.toLowerCase()})...`"
			clearable
			wrapper-class="w-full"
			size="large"
			@clear="resetQueryAndSearch"
			@keyup.enter="triggerNewSearch"
		/>

		<!-- Native Combobox Controls & Pagination Bar -->
		<div class="flex flex-wrap items-center gap-2">
			<Combobox
				:model-value="selectedSort"
				:options="sortComboboxOptions"
				trigger-type="base"
				class="!w-[16rem] min-w-max max-w-full"
				@update:model-value="handleSortChange"
			>
				<template #prefix>
					<span class="font-semibold text-primary">{{ m.sortPrefix }}</span>
				</template>
			</Combobox>

			<IconButton
				v-tooltip="selectedSortOrder === 'desc' ? m.sortOrderDesc : m.sortOrderAsc"
				type="quiet"
				:label="selectedSortOrder === 'desc' ? m.sortOrderDesc : m.sortOrderAsc"
				@click="toggleSortOrder"
			>
				<SortDescIcon v-if="selectedSortOrder === 'desc'" aria-hidden="true" />
				<SortAscIcon v-else aria-hidden="true" />
			</IconButton>

			<TagItem
				v-if="currentType !== 'modpack' && lockedInstance"
				:action="clearLockedInstance"
			>
				<XIcon />
				{{ m.targetInstancePrefix }} {{ lockedInstance.name }}
			</TagItem>

			<Button v-if="hasActiveFilters" size="sm" type="outlined" @click="resetFilters">
				{{ m.resetFilters }}
			</Button>

			<Pagination
				v-if="keyStatus.configured && totalPages > 1"
				:page="pageIndex + 1"
				:count="totalPages"
				class="ml-auto"
				@switch-page="switchPage"
			/>
		</div>

		<!-- Active Filter Chips (matches SearchFilterControl) -->
		<div v-if="activeFilterChips.length > 0" class="flex flex-wrap items-center gap-1.5">
			<TagItem
				v-if="activeFilterChips.length > 1"
				class="transition-transform active:scale-[0.95]"
				:action="clearSidebarFilters"
			>
				<XCircleIcon />
				{{ m.clearAllFilters }}
			</TagItem>
			<TagItem
				v-for="chip in activeFilterChips"
				:key="`cf-chip-${chip.type}-${chip.option}`"
				:action="() => removeSidebarFilter(chip)"
			>
				<XIcon />
				{{ chip.label }}
			</TagItem>
		</div>

		<!-- Results Section with Smooth Transition (uses native ProjectCardList & ProjectCard) -->
		<Transition name="cf-fade" mode="out-in">
			<section v-if="loadingResults" key="loading" class="offline py-12">
				<LoadingIndicator />
			</section>

			<div
				v-else-if="keyStatus.configured && results.length === 0"
				key="empty"
				class="rounded-2xl border border-dashed border-surface-5 bg-bg-raised p-10 flex flex-col items-center gap-3 text-center"
			>
				<PackageIcon class="size-9 text-secondary" aria-hidden="true" />
				<div class="text-base font-semibold text-contrast">{{ m.emptyTitle }}</div>
				<div class="text-sm text-secondary max-w-md">{{ m.emptyDesc }}</div>
				<Button v-if="hasActiveFilters" size="sm" type="outlined" @click="resetFilters">
					{{ m.resetFilters }}
				</Button>
			</div>

			<div v-else-if="results.length > 0" key="results" class="flex flex-col gap-4">
				<ProjectCardList layout="list">
					<ProjectCard
						v-for="mod in results"
						:key="mod.id"
						layout="list"
						:link="() => openProjectDetails(mod)"
						:title="mod.name"
						:icon-url="mod.logo?.thumbnailUrl || mod.logo?.url || undefined"
						:author="
							mod.authors.length > 0
								? {
										name: mod.authors.map((a) => a.name).join(', '),
										link: mod.links?.websiteUrl ?? undefined,
									}
								: undefined
						"
						:summary="mod.summary || m.noDescription"
						:downloads="mod.downloadCount"
						:date-updated="mod.dateModified ?? undefined"
						:date-published="mod.dateCreated ?? undefined"
						:tags="projectCardTags(mod)"
						:max-tags="5"
					>
						<template #actions>
							<Button type="outlined" @click.stop="openProjectDetails(mod)">
								{{ m.filesBtn }}
							</Button>
							<Button
								type="colored"
								color="brand"
								:loading="installingModId === mod.id"
								:disabled="installingModId !== null"
								@click.stop="installModProject(mod)"
							>
								<DownloadIcon class="size-4" aria-hidden="true" />
								{{ installButtonLabel }}
							</Button>
						</template>
					</ProjectCard>
				</ProjectCardList>

				<div
					v-if="totalCount > pageSize"
					class="flex flex-wrap items-center justify-between gap-3 pt-2 text-sm text-secondary"
				>
					<span>{{ m.totalProjectsLabel }} {{ totalCount }}</span>
					<Pagination :page="pageIndex + 1" :count="totalPages" @switch-page="switchPage" />
				</div>
			</div>
		</Transition>

		<!-- Project Details & Files Modal -->
		<NewModal ref="detailModalRef" :header="activeMod?.name ?? m.modalDefaultTitle" max-width="760px">
			<div v-if="activeMod" class="flex flex-col gap-4 min-w-[340px] sm:min-w-[540px]">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<div class="flex items-center gap-2">
						<Button
							size="sm"
							:type="detailTab === 'files' ? 'colored' : 'outlined'"
							:color="detailTab === 'files' ? 'brand' : undefined"
							@click="detailTab = 'files'"
						>
							{{ m.tabFiles }}
						</Button>
						<Button
							size="sm"
							:type="detailTab === 'description' ? 'colored' : 'outlined'"
							:color="detailTab === 'description' ? 'brand' : undefined"
							@click="detailTab = 'description'"
						>
							{{ m.tabDescription }}
						</Button>
					</div>
					<Button
						v-if="activeMod.links?.websiteUrl"
						size="sm"
						type="outlined"
						@click="openExternalPage(activeMod.links.websiteUrl)"
					>
						<ExternalIcon class="size-4" aria-hidden="true" />
						{{ m.openOnCfBtn }}
					</Button>
				</div>

				<div
					v-if="currentType === 'modpack' || activeMod.classId === CF_CLASS_MODPACKS"
					class="flex flex-wrap items-center gap-2 rounded-xl bg-surface-2 p-3 border border-solid border-surface-4"
				>
					<span class="text-sm font-medium text-secondary shrink-0">{{ m.newInstanceNameLabel }}</span>
					<Input v-model="customInstanceName" wrapper-class="flex-1" />
				</div>

				<Transition name="cf-fade" mode="out-in">
					<div v-if="detailTab === 'files'" key="files" class="flex flex-col gap-2 max-h-[420px] overflow-y-auto pr-1">
						<div v-if="loadingFiles" class="p-6 text-center text-secondary">
							{{ m.loadingFiles }}
						</div>
						<div v-else-if="modFiles.length === 0" class="p-6 text-center text-secondary">
							{{ m.noFiles }}
						</div>
						<div
							v-for="file in modFiles"
							:key="file.id"
							class="rounded-xl border border-solid border-surface-4 bg-surface-2 px-3.5 py-2.5 flex items-center justify-between gap-3 transition-colors hover:border-surface-5"
						>
							<div class="min-w-0 flex-1">
								<div class="flex items-center gap-2">
									<span class="font-medium text-sm text-contrast truncate">
										{{ file.displayName || file.fileName }}
									</span>
									<span
										class="rounded-md px-2 py-0.5 text-[11px] font-semibold shrink-0"
										:class="releaseTypeClass(file.releaseType)"
									>
										{{ releaseTypeLabel(file.releaseType) }}
									</span>
								</div>
								<div class="text-xs text-secondary mt-1 flex flex-wrap gap-2">
									<span>{{ formatSize(file.fileLength) }}</span>
									<span>{{ file.gameVersions.slice(0, 6).join(', ') }}</span>
									<span v-if="!file.downloadUrl" class="text-[--color-orange] font-medium">
										{{ m.manualOnly }}
									</span>
								</div>
							</div>
							<Button
								size="sm"
								type="colored"
								color="brand"
								:loading="installingFileId === file.id"
								:disabled="installingModId !== null"
								@click="installModProject(activeMod, file)"
							>
								<DownloadIcon class="size-4" aria-hidden="true" />
								{{
									currentType === 'modpack' || activeMod.classId === CF_CLASS_MODPACKS
										? m.createInstallBtn
										: m.installBtn
								}}
							</Button>
						</div>
					</div>

					<div v-else key="desc" class="max-h-[460px] overflow-y-auto rounded-xl bg-surface-2 p-4">
						<div v-if="loadingDescription" class="p-6 text-center text-secondary">
							{{ m.loadingDescription }}
						</div>
						<ProjectPageDescription v-else :description="modDescription" />
					</div>
				</Transition>
			</div>
		</NewModal>

		<!-- Blocked Files Modal with Downloads Auto-Watcher -->
		<NewModal
			ref="blockedModalRef"
			:header="m.blockedTitle"
			max-width="640px"
			:on-hide="stopDownloadsWatcher"
		>
			<div class="flex flex-col gap-3 min-w-[340px] sm:min-w-[460px]">
				<Admonition type="warning" :header="m.blockedHeader">
					{{ blockedSummary }}
				</Admonition>
				<div class="rounded-xl border border-solid border-brand/50 bg-brand-highlight px-3.5 py-2.5 text-xs font-medium text-contrast flex items-center gap-2.5">
					<RefreshCwIcon class="size-4 animate-spin text-brand shrink-0" aria-hidden="true" />
					<span>{{ m.blockedWatchActive }}</span>
				</div>
				<div class="flex flex-wrap items-center gap-2">
					<Button
						size="sm"
						type="colored"
						color="brand"
						@click="openAllBlockedInBrowser"
					>
						<ExternalIcon class="size-4" aria-hidden="true" />
						{{ m.blockedOpenAllBtn }}
					</Button>
					<Button
						size="sm"
						type="outlined"
						:loading="claimingDownloads"
						@click="checkDownloadsNow"
					>
						<RefreshCwIcon class="size-4" aria-hidden="true" />
						{{ m.blockedScanNowBtn }}
					</Button>
				</div>
				<div class="flex flex-col gap-2 max-h-[300px] overflow-y-auto">
					<div
						v-for="item in blockedFiles"
						:key="item.fileId"
						class="rounded-xl border border-solid border-surface-4 bg-surface-2 px-3 py-2 flex items-center justify-between gap-3"
					>
						<span class="text-sm text-contrast truncate">{{ item.fileName }}</span>
						<Button
							size="sm"
							type="outlined"
							@click="openExternalPage(item.downloadPageUrl)"
						>
							<ExternalIcon class="size-4" aria-hidden="true" />
							{{ m.downloadBtn }}
						</Button>
					</div>
				</div>
				<div class="flex justify-end pt-2">
					<Button @click="blockedModalRef?.hide()">{{ m.closeBtn }}</Button>
				</div>
			</div>
		</NewModal>

		<!-- Instance Picker Modal (matches Modrinth ContentInstallModal) -->
		<ContentInstallModal
			ref="installModalRef"
			:instances="installModalInstances"
			:loaders="ALL_INSTALL_LOADERS"
			:compatible-loaders="installModalCompatibleLoaders"
			:game-versions="installModalGameVersions"
			:release-game-versions="installModalReleaseGameVersions"
			:loading="installModalLoading"
			:default-tab="installModalDefaultTab"
			:preferred-loader="installModalPreferredLoader"
			:preferred-game-version="installModalPreferredGameVersion"
			:project-info="installModalProjectInfo"
			@install="handleCfModalInstallToInstance"
			@create-and-install="handleCfModalCreateAndInstall"
			@navigate="handleCfModalNavigate"
		/>

		<Teleport v-if="sidebarReady && curseforgeRouteActive" to="#sidebar-teleport-target">
			<div class="flex flex-col">
				<SearchSidebarFilter
					v-for="filterType in sidebarFilterTypes"
					:key="`cf-filter-${currentType}-${filterType.id}`"
					v-model:selected-filters="selectedFilters"
					v-model:toggled-groups="toggledGroups"
					:provided-filters="[]"
					:filter-type="filterType"
					:project-type="currentType"
					class="border-0 border-b-[1px] [&:first-child>button]:pt-4 last:border-b-0 border-[--brand-gradient-border] border-solid"
					button-class="button-animation flex flex-col gap-1 px-3 py-3 w-full bg-transparent cursor-pointer border-none hover:bg-button-bg"
					content-class="mt-2 mb-3"
					inner-panel-class="ml-2 mr-3"
					:open-by-default="true"
				>
					<template #header>
						<h3 class="text-base m-0">{{ filterType.formatted_name }}</h3>
					</template>
					<template #prefix>
						<p
							v-if="filterType.id === 'game_version' && selectedGameVersions.length >= 4"
							class="mx-3 mb-2 mt-0 text-xs text-secondary"
						>
							{{ m.filterMaxVersionsHint }}
						</p>
						<p
							v-else-if="filterType.id === 'category' && selectedCategoryIds.length >= 10"
							class="mx-3 mb-2 mt-0 text-xs text-secondary"
						>
							{{ m.filterMaxCategoriesHint }}
						</p>
					</template>
					<template #option="{ filter, option }">
						<component
							:is="option.icon"
							v-if="option.icon && typeof option.icon !== 'string'"
							class="h-4 w-4 shrink-0"
							:style="
								filter.id === 'loader'
									? { color: `var(--color-platform-${option.id})` }
									: undefined
							"
							aria-hidden="true"
						/>
						<span
							class="truncate text-sm"
							:style="
								filter.id === 'loader'
									? { color: `var(--color-platform-${option.id})` }
									: undefined
							"
						>
							{{ option.formatted_name ?? option.id }}
						</span>
					</template>
				</SearchSidebarFilter>

				<div
					v-if="loadingCategories && activeCategories.length === 0"
					class="px-4 py-3 text-xs text-secondary border-0 border-t-[1px] border-solid border-[--brand-gradient-border]"
				>
					{{ m.filterLoadingCategories }}
				</div>
				<div
					v-else-if="!keyStatus.configured"
					class="px-4 py-3 text-xs text-secondary border-0 border-t-[1px] border-solid border-[--brand-gradient-border]"
				>
					{{ m.filterConfigureKeyHint }}
				</div>
			</div>
		</Teleport>
	</div>
</template>

<style scoped>
.cf-fade-enter-active,
.cf-fade-leave-active {
	transition:
		opacity 0.18s ease,
		transform 0.18s ease;
}

.cf-fade-enter-from,
.cf-fade-leave-to {
	opacity: 0;
	transform: translateY(4px);
}
</style>
