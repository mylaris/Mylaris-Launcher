<script setup lang="ts">
import {
	CheckIcon,
	CompassIcon,
	CurseForgeIcon,
	DownloadIcon,
	ExternalIcon,
	PackageIcon,
	PlusIcon,
	RefreshCwIcon,
	SearchIcon,
	SortAscIcon,
	SortDescIcon,
	SparklesIcon,
	TrashIcon,
	XCircleIcon,
	XIcon,
	getLoaderIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	Combobox,
	type ComboboxOption,
	type FilterType,
	type FilterValue,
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
	injectNotificationManager,
} from '@modrinth/ui'
import { openUrl } from '@tauri-apps/plugin-opener'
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
	cfSetApiKey,
} from '@/helpers/curseforge'
import { getCurseForgeCategoryIcon } from '@/helpers/curseforge-icons'
import { list as listInstances } from '@/helpers/instance'
import { syncAllPacksAndImportCurseForge } from '@/helpers/pack-sync'
import { get_game_versions } from '@/helpers/tags'
import type { GameInstance } from '@/helpers/types'
import i18n from '@/i18n.config'
import { useRootBreadcrumb } from '@/shared/breadcrumbs'

type CfProjectType = 'modpack' | 'mod' | 'resourcepack' | 'shader'

const NEW_INSTANCE_OPTION = '__new__'
const CF_FULL_KEY_PATTERN = /\$2a\$10\$[A-Za-z0-9./$+=_-]{50,65}/
const CF_PARTIAL_KEY_PATTERN = /\$2a\$10\$[A-Za-z0-9./$+=_-]{10,49}/
const CF_CONSOLE_URL = 'https://console.curseforge.com/#/api-keys'

const route = useRoute()
const router = useRouter()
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
	apiKeyConnected: 'Ключ:',
	apiKeyReady: 'подключен',
	apiKeyConfigure: 'Подключить ключ',
	keyCardManageTitle: 'Управление API-ключом CurseForge',
	keyCardSetupTitle: 'Подключение CurseForge API',
	keyCardManageDesc: 'Ключ проверен через поиск CurseForge и активен. Источник:',
	keyCardSetupDesc:
		'CurseForge требует личный бесплатный API-ключ. Откройте консоль, нажмите именно иконку копирования (два квадрата) рядом с ключом и вернитесь в лаунчер.',
	hideBtn: 'Скрыть',
	step1: 'Нажмите «Открыть консоль CurseForge» и войдите в аккаунт',
	step2: 'Нажмите иконку копирования справа от ключа (не выделяйте поле мышью — там показана лишь часть строки)',
	step3: 'Вернитесь сюда или нажмите Ctrl+V — ключ проверится сам',
	waitingKeyBanner:
		'Ожидаем копирования ключа из CurseForge Console... После возврата в окно ключ подключится автоматически.',
	keyErrorTitle: 'Ошибка проверки ключа',
	openConsoleBtn: 'Открыть консоль CurseForge',
	pasteClipboardBtn: 'Вставить из буфера и подключить',
	deleteKeyBtn: 'Удалить ключ',
	manualKeyPlaceholder: 'Или вставьте полный 60-символьный ключ ($2a$10$...)',
	saveCheckBtn: 'Проверить и сохранить',
	searchPlaceholderPrefix: 'Поиск в CurseForge:',
	sortPrefix: 'Сортировка:',
	sortOrderDesc: 'По убыванию',
	sortOrderAsc: 'По возрастанию',
	targetPrefix: 'Куда:',
	filterGameVersion: 'Версия игры',
	filterLoader: 'Загрузчик',
	filterCategories: 'Категории',
	filterShowAllVersions: 'Показать все версии',
	filterLoadingCategories: 'Загрузка категорий...',
	filterMaxVersionsHint: 'CurseForge позволяет выбрать до 4 версий одновременно.',
	filterMaxCategoriesHint: 'CurseForge позволяет выбрать до 10 категорий одновременно.',
	filterConfigureKeyHint: 'Подключите API-ключ, чтобы загрузить категории CurseForge.',
	clearAllFilters: 'Сбросить все фильтры',
	newInstanceOption: '+ Создать новый инстанс автоматически',
	refreshInstancesTooltip: 'Обновить список инстансов',
	resetFilters: 'Сбросить фильтры',
	newInstanceHintEmpty:
		'Пока нет ни одного инстанса — при установке лаунчер сам создаст подходящий инстанс и установит выбранный файл.',
	newInstanceHintChosen:
		'Для выбранного файла будет автоматически создан отдельный инстанс под его версию и загрузчик.',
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
	notifKeyAutoTitle: 'Ключ CurseForge подключен автоматически',
	notifKeyManualTitle: 'Ключ CurseForge подключен',
	notifKeySavedText: 'Ключ проверен через поиск CurseForge и готов к работе.',
	notifKeyRemovedTitle: 'Ключ CurseForge отключен',
	notifKeyRemovedText: 'Сохраненный API-ключ удален.',
	notifKeyErrorTitle: 'Не удалось подключить ключ CurseForge',
	notifSearchErrorTitle: 'Ошибка поиска CurseForge',
	notifFilesErrorTitle: 'Ошибка загрузки списка файлов',
	notifInstallErrorTitle: 'Ошибка установки из CurseForge',
	notifPartialKeyError:
		'Ключ скопирован не полностью (выделена только видимая часть поля). Нажмите иконку копирования (два квадрата справа) в консоли CurseForge.',
	notifClipboardEmpty:
		'В буфере обмена не найден полный API-ключ CurseForge ($2a$10$...). Нажмите кнопку копирования в консоли CurseForge.',
	notifClipboardDenied: 'Не удалось прочитать буфер обмена автоматически. Нажмите Ctrl+V в поле ключа.',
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
	newInstanceFallbackName: 'новый инстанс',
	selectedInstanceFallbackName: 'выбранный инстанс',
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
	apiKeyConnected: 'Key:',
	apiKeyReady: 'active',
	apiKeyConfigure: 'Connect API Key',
	keyCardManageTitle: 'Manage CurseForge API Key',
	keyCardSetupTitle: 'Connect CurseForge API',
	keyCardManageDesc: 'API key is verified against CurseForge search and active. Source:',
	keyCardSetupDesc:
		'CurseForge requires a free personal API key. Open the console, click the Copy icon (two squares) next to the key — do not drag-select the truncated box — and return here.',
	hideBtn: 'Hide',
	step1: 'Click "Open CurseForge Console" and sign in to your account',
	step2: 'Click the Copy icon on the right of the key (the text input only displays part of the key)',
	step3: 'Switch back here or press Ctrl+V — the key will verify automatically',
	waitingKeyBanner:
		'Waiting for API key from CurseForge Console... Switch back to this window after copying to connect automatically.',
	keyErrorTitle: 'API key verification failed',
	openConsoleBtn: 'Open CurseForge Console',
	pasteClipboardBtn: 'Paste from clipboard & connect',
	deleteKeyBtn: 'Remove Key',
	manualKeyPlaceholder: 'Or paste full 60-character key ($2a$10$...)',
	saveCheckBtn: 'Verify & Save',
	searchPlaceholderPrefix: 'Search CurseForge',
	sortPrefix: 'Sort:',
	sortOrderDesc: 'Descending',
	sortOrderAsc: 'Ascending',
	targetPrefix: 'Target:',
	filterGameVersion: 'Game version',
	filterLoader: 'Loader',
	filterCategories: 'Categories',
	filterShowAllVersions: 'Show all versions',
	filterLoadingCategories: 'Loading categories...',
	filterMaxVersionsHint: 'CurseForge allows up to 4 versions at once.',
	filterMaxCategoriesHint: 'CurseForge allows up to 10 categories at once.',
	filterConfigureKeyHint: 'Connect an API key to load CurseForge categories.',
	clearAllFilters: 'Clear all filters',
	newInstanceOption: '+ Create new instance automatically',
	refreshInstancesTooltip: 'Refresh instances',
	resetFilters: 'Reset filters',
	newInstanceHintEmpty:
		'No instances yet — clicking Install will automatically create a compatible instance and install the file.',
	newInstanceHintChosen:
		'Auto-create mode active: a separate instance will be created for the installed file.',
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
	notifKeyAutoTitle: 'CurseForge API key connected automatically',
	notifKeyManualTitle: 'CurseForge API key connected',
	notifKeySavedText: 'Verified against CurseForge search API and ready to browse.',
	notifKeyRemovedTitle: 'CurseForge API key cleared',
	notifKeyRemovedText: 'Saved API key was removed.',
	notifKeyErrorTitle: 'Could not connect CurseForge API key',
	notifSearchErrorTitle: 'CurseForge search error',
	notifFilesErrorTitle: 'Could not load project files',
	notifInstallErrorTitle: 'CurseForge install failed',
	notifPartialKeyError:
		'Incomplete key copied (only the visible portion of the input box was selected). Use the Copy icon button in CurseForge Console.',
	notifClipboardEmpty:
		'No full CurseForge API key ($2a$10$...) found in clipboard. Click the Copy button in CurseForge Console.',
	notifClipboardDenied: 'Could not read clipboard automatically. Press Ctrl+V in the key field.',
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
	newInstanceFallbackName: 'new instance',
	selectedInstanceFallbackName: 'selected instance',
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

const CF_LOADER_SLUG_BY_ID: Record<number, 'forge' | 'fabric' | 'quilt' | 'neoforge'> = {
	1: 'forge',
	4: 'fabric',
	5: 'quilt',
	6: 'neoforge',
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

const activeCategoryIndex = computed(() =>
	Math.max(
		0,
		projectTabs.value.findIndex((tab) => tab.id === currentType.value),
	),
)

const categoryNavLinks = computed(() =>
	projectTabs.value.map((tab) => ({
		label: tab.label,
		href: `#${tab.id}`,
	})),
)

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
const apiKeyInput = ref('')
const showKeySettings = ref(false)
const savingKey = ref(false)
const keyError = ref<string | null>(null)
const awaitingConsoleReturn = ref(false)
const lastRejectedKey = ref<string | null>(null)
const checkingClipboard = ref(false)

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
const selectedInstanceId = ref<string>(NEW_INSTANCE_OPTION)
const refreshingInstances = ref(false)
const syncingPacks = ref(false)
const creatingShortcut = ref(false)

const installingModId = ref<number | null>(null)
const installingFileId = ref<number | null>(null)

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

const instanceComboboxOptions = computed<ComboboxOption<string>[]>(() => [
	{ value: NEW_INSTANCE_OPTION, label: m.value.newInstanceOption, icon: PlusIcon },
	...instances.value.map((inst) => ({
		value: inst.id,
		label: `${inst.name} (${inst.game_version} · ${inst.loader})`,
	})),
])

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

const selectedInstanceLabel = computed(() => {
	if (selectedInstanceId.value === NEW_INSTANCE_OPTION) {
		return m.value.newInstanceFallbackName
	}
	const found = instances.value.find((inst) => inst.id === selectedInstanceId.value)
	return found ? found.name : m.value.selectedInstanceFallbackName
})

const installButtonLabel = computed(() => {
	if (currentType.value === 'modpack') return m.value.installPackBtn
	if (selectedInstanceId.value === NEW_INSTANCE_OPTION) return m.value.createInstallBtn
	return m.value.installBtn
})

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

function extractFullCfKey(text: string): string | null {
	const match = text.match(CF_FULL_KEY_PATTERN)
	return match ? match[0] : null
}

function hasPartialCfKey(text: string): boolean {
	return !CF_FULL_KEY_PATTERN.test(text) && CF_PARTIAL_KEY_PATTERN.test(text)
}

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

function arraysEqual(a: readonly string[], b: readonly string[]): boolean {
	return a.length === b.length && a.every((item, idx) => item === b[idx])
}

function applyInstanceDefaults(instanceId: string, triggerRefreshIfChanged = true) {
	if (!instanceId || instanceId === NEW_INSTANCE_OPTION) return
	const inst = instances.value.find((item) => item.id === instanceId)
	if (!inst) return

	let changed = false
	let nextFilters = [...selectedFilters.value]

	if (inst.game_version && !arraysEqual(selectedGameVersions.value, [inst.game_version])) {
		nextFilters = nextFilters.filter((f) => f.type !== 'game_version')
		nextFilters.push({ type: 'game_version', option: inst.game_version, negative: false })
		changed = true
	}

	const mappedLoaderId = CF_LOADER_MAP[inst.loader.toLowerCase()] ?? 0
	const targetLoaderSlug = CF_LOADER_SLUG_BY_ID[mappedLoaderId]
	if (currentType.value === 'mod' || currentType.value === 'modpack') {
		const currentSlugs = selectedFilters.value
			.filter((f) => f.type === 'loader')
			.map((f) => f.option)
		const expectedSlugs = targetLoaderSlug ? [targetLoaderSlug] : []
		if (!arraysEqual(currentSlugs, expectedSlugs)) {
			nextFilters = nextFilters.filter((f) => f.type !== 'loader')
			if (targetLoaderSlug) {
				nextFilters.push({ type: 'loader', option: targetLoaderSlug, negative: false })
			}
			changed = true
		}
	}

	if (changed) {
		updateFiltersQuietly(() => nextFilters)
		if (triggerRefreshIfChanged && keyStatus.value.configured) {
			triggerNewSearch()
		}
	}
}

function handleTargetInstanceChange(nextInstanceId: string) {
	selectedInstanceId.value = nextInstanceId
	applyInstanceDefaults(nextInstanceId, true)
}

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

async function refreshInstancesList(preferredId?: string) {
	refreshingInstances.value = true
	try {
		const list = await listInstances()
		instances.value = list

		if (preferredId && list.some((item) => item.id === preferredId)) {
			selectedInstanceId.value = preferredId
			return
		}

		const queryInstance = typeof route.query.i === 'string' ? route.query.i : ''
		if (queryInstance && list.some((item) => item.id === queryInstance)) {
			selectedInstanceId.value = queryInstance
		} else if (
			selectedInstanceId.value !== NEW_INSTANCE_OPTION &&
			list.some((item) => item.id === selectedInstanceId.value)
		) {
			return
		} else if (list.length > 0) {
			selectedInstanceId.value = list[0].id
		} else {
			selectedInstanceId.value = NEW_INSTANCE_OPTION
		}
	} finally {
		refreshingInstances.value = false
	}
}

async function loadKeyStatusAndInstances() {
	try {
		const [status] = await Promise.all([cfGetApiKeyStatus(), refreshInstancesList()])
		applyInstanceDefaults(selectedInstanceId.value, false)
		keyStatus.value = status
		showKeySettings.value = !status.configured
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

		const response = await cfSearch({
			query: queryTrimmed || null,
			classId: currentClassId.value,
			gameVersions: gameVersionsFilter.length > 0 ? gameVersionsFilter : null,
			modLoaderTypes: loadersFilter.length > 0 ? loadersFilter : null,
			categoryIds: categoriesFilter.length > 0 ? categoriesFilter : null,
			sortField: selectedSort.value,
			sortOrder: selectedSortOrder.value,
			index: pageIndex.value * pageSize,
			pageSize,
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

async function saveCandidateApiKey(rawKey: string | null, options: { auto?: boolean } = {}) {
	if (savingKey.value) return
	savingKey.value = true
	keyError.value = null

	try {
		const status = await cfSetApiKey(rawKey)
		keyStatus.value = status
		apiKeyInput.value = ''

		if (status.configured) {
			awaitingConsoleReturn.value = false
			lastRejectedKey.value = null
			showKeySettings.value = false
			addNotification({
				title: options.auto ? m.value.notifKeyAutoTitle : m.value.notifKeyManualTitle,
				text: m.value.notifKeySavedText,
				type: 'success',
			})
			pageIndex.value = 0
			void ensureCategoriesForClass(currentClassId.value)
			await runSearch()
		} else {
			results.value = []
			totalCount.value = 0
			showKeySettings.value = true
			addNotification({
				title: m.value.notifKeyRemovedTitle,
				text: m.value.notifKeyRemovedText,
				type: 'info',
			})
		}
	} catch (error) {
		const msg = errorMessageOf(error)
		keyError.value = msg
		if (rawKey) {
			lastRejectedKey.value = rawKey.trim()
		}
		if (!options.auto) {
			addNotification({
				title: m.value.notifKeyErrorTitle,
				text: msg,
				type: 'error',
			})
		}
	} finally {
		savingKey.value = false
	}
}

async function handleSaveApiKey() {
	const raw = apiKeyInput.value.trim()
	if (raw && hasPartialCfKey(raw)) {
		keyError.value = m.value.notifPartialKeyError
		return
	}
	await saveCandidateApiKey(raw || null)
}

async function handleClearApiKey() {
	apiKeyInput.value = ''
	keyError.value = null
	await saveCandidateApiKey(null)
}

function openCurseForgeConsole() {
	awaitingConsoleReturn.value = true
	keyError.value = null
	void openUrl(CF_CONSOLE_URL)
}

async function handlePasteFromClipboard(silentIfMissing = false) {
	if (checkingClipboard.value || savingKey.value) return
	if (!navigator.clipboard?.readText) {
		if (!silentIfMissing) {
			keyError.value = m.value.notifClipboardDenied
		}
		return
	}

	checkingClipboard.value = true
	try {
		const clipText = await navigator.clipboard.readText()
		const matched = extractFullCfKey(clipText)
		if (!matched) {
			if (!silentIfMissing) {
				keyError.value = hasPartialCfKey(clipText)
					? m.value.notifPartialKeyError
					: m.value.notifClipboardEmpty
			}
			return
		}

		if (silentIfMissing && matched === lastRejectedKey.value) {
			return
		}

		apiKeyInput.value = matched
		await saveCandidateApiKey(matched, { auto: silentIfMissing })
	} catch {
		if (!silentIfMissing) {
			keyError.value = m.value.notifClipboardDenied
		}
	} finally {
		checkingClipboard.value = false
	}
}

function handleWindowFocus() {
	if (awaitingConsoleReturn.value && !keyStatus.value.configured && !savingKey.value) {
		void handlePasteFromClipboard(true)
	}
}

function handleGlobalPaste(event: ClipboardEvent) {
	if (keyStatus.value.configured && !showKeySettings.value) return
	const pasted = event.clipboardData?.getData('text') ?? ''
	if (hasPartialCfKey(pasted)) {
		keyError.value = m.value.notifPartialKeyError
		return
	}
	const matched = extractFullCfKey(pasted)
	if (!matched || matched === lastRejectedKey.value || savingKey.value) return

	event.preventDefault()
	apiKeyInput.value = matched
	void saveCandidateApiKey(matched, { auto: true })
}

async function handleSyncPacks() {
	if (syncingPacks.value) return
	syncingPacks.value = true
	try {
		const { syncedCount, importedCount } = await syncAllPacksAndImportCurseForge()
		await refreshInstancesList()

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
	window.addEventListener('focus', handleWindowFocus)
	window.addEventListener('paste', handleGlobalPaste)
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
	window.removeEventListener('focus', handleWindowFocus)
	window.removeEventListener('paste', handleGlobalPaste)
	cancelSearchDebounce()
	stopDownloadsWatcher()
})

function switchType(type: CfProjectType) {
	const queryInstance =
		selectedInstanceId.value && selectedInstanceId.value !== NEW_INSTANCE_OPTION
			? selectedInstanceId.value
			: undefined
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

function handleCategoryTabClick(index: number) {
	const target = projectTabs.value[index]
	if (target) {
		switchType(target.id)
	}
}

function switchToModrinth() {
	const queryInstance =
		selectedInstanceId.value && selectedInstanceId.value !== NEW_INSTANCE_OPTION
			? selectedInstanceId.value
			: undefined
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
		const [filesRes, desc] = await Promise.all([
			cfGetModFiles({
				modId: mod.id,
				gameVersion: singleGameVersionFilter.value,
				modLoaderType: singleLoaderFilter.value,
				index: 0,
				pageSize: 30,
			}),
			cfGetModDescription(mod.id),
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

async function installModProject(mod: CfMod, specificFileId?: number) {
	let targetFileId = specificFileId
	if (!targetFileId) {
		try {
			const filesRes = await cfGetModFiles({
				modId: mod.id,
				gameVersion: singleGameVersionFilter.value,
				modLoaderType: singleLoaderFilter.value,
				index: 0,
				pageSize: 10,
			})
			const bestFile = filesRes.data[0] ?? mod.latestFiles[0]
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
		if (mod.classId === CF_CLASS_MODPACKS || currentType.value === 'modpack') {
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
			await refreshInstancesList(res.instanceId)

			if (res.blockedFiles.length > 0) {
				const summary = isRu.value
					? `Сборка "${res.instanceName}" создана (установлено файлов: ${res.installedFiles}${extra}), но ${res.blockedFiles.length} файл(ов) требуют загрузки через браузер:`
					: `Modpack "${res.instanceName}" was created with ${res.installedFiles} file(s)${extra}, but ${res.blockedFiles.length} file(s) require browser download:`
				openBlockedFilesWorkflow(res.instanceId, res.blockedFiles, summary, res.instanceId)
			} else {
				addNotification({
					title: m.value.notifPackInstalledTitle,
					text: isRu.value
						? `Создан инстанс "${res.instanceName}" (файлов: ${res.installedFiles})${extra}.`
						: `Created "${res.instanceName}" with ${res.installedFiles} file(s)${extra}.`,
					type: 'success',
				})
				if (router.currentRoute.value.path.startsWith('/curseforge')) {
					await router.push(`/instance/${encodeURIComponent(res.instanceId)}`)
				}
			}
			return
		}

		if (selectedInstanceId.value === NEW_INSTANCE_OPTION || !selectedInstanceId.value) {
			const res = await cfInstallModToNewInstance(
				mod.id,
				targetFileId,
				mod.name,
				selectedGameVersions.value[0] ?? null,
				currentType.value === 'mod' ? (selectedLoaders.value[0] ?? null) : null,
			)
			await refreshInstancesList(res.instanceId)
			const extra = formatInstallExtra(res.installedDependencies, res.mirroredFromModrinth)
			detailModalRef.value?.hide()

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
			return
		}

		const targetInstId = selectedInstanceId.value
		const res = await cfInstallModFile(targetInstId, mod.id, targetFileId)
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
					? `${res.fileName} добавлен в "${selectedInstanceLabel.value}"${extra}.`
					: `Installed ${res.fileName} to "${selectedInstanceLabel.value}"${extra}.`,
				type: 'success',
			})
		}

		if (pendingBlocked.length > 0) {
			const summary = isRu.value
				? `${pendingBlocked.length} файл(ов) для "${mod.name}" требуют скачивания в браузере:`
				: `${pendingBlocked.length} file(s) for "${mod.name}" require browser download:`
			openBlockedFilesWorkflow(targetInstId, pendingBlocked, summary)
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
		<div class="flex flex-wrap items-center justify-between gap-3">
			<div class="flex flex-wrap items-center gap-3">
				<NavTabs
					mode="local"
					:active-index="1"
					:links="sourceNavLinks"
					@tab-click="handleSourceTabClick"
				/>
				<NavTabs
					mode="local"
					:active-index="activeCategoryIndex"
					:links="categoryNavLinks"
					@tab-click="handleCategoryTabClick"
				/>
			</div>

			<div class="flex flex-wrap items-center gap-2">
				<Button
					size="sm"
					type="outlined"
					:loading="syncingPacks"
					@click="handleSyncPacks"
				>
					<RefreshCwIcon class="size-4" aria-hidden="true" />
					{{ m.syncPacks }}
				</Button>
				<Button
					size="sm"
					type="outlined"
					:loading="creatingShortcut"
					@click="handleCreateShortcut"
				>
					<ExternalIcon class="size-4" aria-hidden="true" />
					{{ m.desktopShortcut }}
				</Button>
				<Button
					size="sm"
					:type="keyStatus.configured ? 'outlined' : 'colored'"
					:color="keyStatus.configured ? undefined : 'brand'"
					@click="showKeySettings = !showKeySettings"
				>
					<span
						class="size-2 rounded-full shrink-0"
						:class="keyStatus.configured ? 'bg-[--color-green]' : 'bg-[--color-orange]'"
					/>
					<span v-if="keyStatus.configured">
						{{ m.apiKeyConnected }} {{ keyStatus.maskedKey ?? m.apiKeyReady }}
					</span>
					<span v-else>{{ m.apiKeyConfigure }}</span>
				</Button>
			</div>
		</div>

		<!-- Smooth API Key Onboarding & Settings Card -->
		<Transition name="cf-fade">
			<div
				v-if="showKeySettings || !keyStatus.configured"
				class="rounded-2xl border border-solid border-surface-4 bg-bg-raised p-5 flex flex-col gap-4 card-shadow"
			>
				<div class="flex flex-wrap items-start justify-between gap-4">
					<div class="flex flex-col gap-1 max-w-3xl">
						<div class="flex items-center gap-2 text-base font-bold text-contrast">
							<SparklesIcon class="size-5 text-brand shrink-0" aria-hidden="true" />
							<span>
								{{ keyStatus.configured ? m.keyCardManageTitle : m.keyCardSetupTitle }}
							</span>
						</div>
						<p class="m-0 text-sm text-secondary leading-relaxed">
							<template v-if="keyStatus.configured">
								{{ m.keyCardManageDesc }} <code>{{ keyStatus.maskedKey }}</code> ({{ keyStatus.source }}).
							</template>
							<template v-else>
								{{ m.keyCardSetupDesc }}
							</template>
						</p>
					</div>

					<Button
						v-if="keyStatus.configured"
						size="sm"
						type="outlined"
						@click="showKeySettings = false"
					>
						{{ m.hideBtn }}
					</Button>
				</div>

				<div
					v-if="!keyStatus.configured"
					class="grid grid-cols-1 md:grid-cols-3 gap-2.5 text-xs text-secondary"
				>
					<div class="rounded-xl border border-solid border-surface-4 bg-surface-3 px-3.5 py-2.5 flex items-center gap-2.5">
						<span class="size-5 rounded-full bg-brand text-[--color-accent-contrast] font-bold flex items-center justify-center shrink-0">1</span>
						<span>{{ m.step1 }}</span>
					</div>
					<div class="rounded-xl border border-solid border-surface-4 bg-surface-3 px-3.5 py-2.5 flex items-center gap-2.5">
						<span class="size-5 rounded-full bg-brand text-[--color-accent-contrast] font-bold flex items-center justify-center shrink-0">2</span>
						<span>{{ m.step2 }}</span>
					</div>
					<div class="rounded-xl border border-solid border-surface-4 bg-surface-3 px-3.5 py-2.5 flex items-center gap-2.5">
						<span class="size-5 rounded-full bg-brand text-[--color-accent-contrast] font-bold flex items-center justify-center shrink-0">3</span>
						<span>{{ m.step3 }}</span>
					</div>
				</div>

				<div
					v-if="awaitingConsoleReturn && !keyStatus.configured"
					class="rounded-xl border border-solid border-brand/50 bg-brand-highlight px-3.5 py-2.5 text-xs font-medium text-contrast flex items-center gap-2"
				>
					<RefreshCwIcon class="size-4 animate-spin text-brand shrink-0" aria-hidden="true" />
					<span>{{ m.waitingKeyBanner }}</span>
				</div>

				<Admonition v-if="keyError" type="critical" :header="m.keyErrorTitle">
					{{ keyError }}
				</Admonition>

				<div class="flex flex-wrap items-center gap-2">
					<Button
						size="sm"
						type="colored"
						color="brand"
						@click="openCurseForgeConsole"
					>
						<ExternalIcon class="size-4" aria-hidden="true" />
						{{ m.openConsoleBtn }}
					</Button>
					<Button
						size="sm"
						type="outlined"
						:loading="savingKey"
						@click="handlePasteFromClipboard(false)"
					>
						<SparklesIcon class="size-4 text-brand" aria-hidden="true" />
						{{ m.pasteClipboardBtn }}
					</Button>
					<Button
						v-if="keyStatus.configured && keyStatus.source === 'settings'"
						size="sm"
						type="outlined"
						color="red"
						:loading="savingKey"
						@click="handleClearApiKey"
					>
						<TrashIcon class="size-4" aria-hidden="true" />
						{{ m.deleteKeyBtn }}
					</Button>
				</div>

				<div class="flex flex-wrap items-center gap-2 border-0 border-t border-solid border-surface-4 pt-3">
					<Input
						v-model="apiKeyInput"
						type="password"
						:placeholder="m.manualKeyPlaceholder"
						wrapper-class="min-w-[260px] flex-1"
						@keyup.enter="handleSaveApiKey"
					/>
					<Button
						size="sm"
						type="colored"
						color="brand"
						:loading="savingKey"
						:disabled="!apiKeyInput.trim()"
						@click="handleSaveApiKey"
					>
						<CheckIcon class="size-4" aria-hidden="true" />
						{{ m.saveCheckBtn }}
					</Button>
				</div>
			</div>
		</Transition>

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

			<Button
				v-tooltip="selectedSortOrder === 'desc' ? m.sortOrderDesc : m.sortOrderAsc"
				size="sm"
				type="outlined"
				@click="toggleSortOrder"
			>
				<SortDescIcon v-if="selectedSortOrder === 'desc'" class="size-4" aria-hidden="true" />
				<SortAscIcon v-else class="size-4" aria-hidden="true" />
			</Button>

			<template v-if="currentType !== 'modpack'">
				<Combobox
					:model-value="selectedInstanceId"
					:options="instanceComboboxOptions"
					trigger-type="base"
					class="!w-[19rem] min-w-max max-w-full"
					@update:model-value="handleTargetInstanceChange"
				>
					<template #prefix>
						<span class="font-semibold text-primary">{{ m.targetPrefix }}</span>
					</template>
				</Combobox>

				<Button
					v-tooltip="m.refreshInstancesTooltip"
					size="sm"
					type="outlined"
					:loading="refreshingInstances"
					@click="refreshInstancesList()"
				>
					<RefreshCwIcon class="size-4" aria-hidden="true" />
				</Button>
			</template>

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

		<div
			v-if="currentType !== 'modpack' && selectedInstanceId === NEW_INSTANCE_OPTION"
			class="flex items-center gap-2 rounded-xl bg-bg-raised border border-solid border-surface-4 px-3.5 py-2 text-xs text-secondary"
		>
			<PlusIcon class="size-3.5 text-brand shrink-0" aria-hidden="true" />
			<span>
				{{ instances.length === 0 ? m.newInstanceHintEmpty : m.newInstanceHintChosen }}
			</span>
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
								@click="installModProject(activeMod, file.id)"
							>
								<DownloadIcon class="size-4" aria-hidden="true" />
								{{
									currentType === 'modpack' || selectedInstanceId === NEW_INSTANCE_OPTION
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
