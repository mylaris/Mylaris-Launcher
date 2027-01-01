<script setup lang="ts">
import {
	CodeIcon,
	EditIcon,
	ExternalIcon,
	FileCodeIcon,
	FolderOpenIcon,
	GlobeIcon,
	PaintbrushIcon,
	PaletteIcon,
	PlusIcon,
	RefreshCwIcon,
	TrashIcon,
	UploadIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	injectNotificationManager,
	Input,
	NewModal,
	Textarea,
	Toggle,
} from '@modrinth/ui'
import { computed, onMounted, ref, watch } from 'vue'

import { type ParsedThemeFile, useCustomThemes } from '@/composables/use-custom-themes'
import ThemeStudioPanel from './theme-studio-panel.vue'
import { cfCreateDesktopShortcut } from '@/helpers/curseforge'
import i18n from '@/i18n.config'

const customThemes = useCustomThemes()
const { addNotification } = injectNotificationManager()

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

const messagesRu = {
	accentTitle: 'Акцент и скругление интерфейса',
	accentDesc: 'Настраивайте цвет акцента и скругление углов без редактирования CSS.',
	accentColorLabel: 'Цвет акцента',
	customColorBtn: 'Свой цвет',
	resetBtn: 'Сбросить',
	radiusLabel: 'Скругление углов',
	customThemesTitle: 'Пользовательские темы (Vencord-стиль CSS)',
	customThemesDesc:
		'Подключайте локальные .theme.css с @name/@author, удаленные HTTPS-стили или Quick CSS.',
	tabStudio: 'Студия и обои',
	tabInstalled: 'Установленные',
	tabOnline: 'Онлайн-темы',
	tabQuickCss: 'Quick CSS',
	createThemeBtn: 'Создать тему',
	importCssBtn: 'Импорт .css',
	openFolderBtn: 'Открыть папку тем',
	reloadBtn: 'Обновить',
	themesDirLabel: 'Папка тем:',
	emptyThemes:
		'Файлы .css пока не найдены. Создайте шаблон, импортируйте .theme.css или добавьте файл в папку и нажмите «Обновить».',
	byPrefix: 'автор:',
	editCssBtn: 'Редактировать CSS',
	deleteBtn: 'Удалить',
	onlineHeader: 'Ссылки на HTTPS-темы',
	onlineDesc:
		'Вставьте по одной прямой HTTPS-ссылке на .theme.css в каждой строке (например raw-ссылку с GitHub). Подключайте только проверенные стили.',
	applyUrlsBtn: 'Применить и загрузить URL',
	failedPrefix: 'Ошибка:',
	activeLabel: 'Активна',
	quickCssDesc: 'Изменения применяются ко всему лаунчеру мгновенно и сохраняются автоматически.',
	docsHint: 'Документация: docs-mylaris/themes.md',
	clearQuickCssBtn: 'Очистить Quick CSS',
	createModalTitle: 'Создать тему',
	themeNameLabel: 'Название темы',
	authorLabel: 'Автор',
	cancelBtn: 'Отмена',
	createEditBtn: 'Создать и открыть',
	editPrefix: 'Редактирование',
	saveApplyBtn: 'Сохранить и применить',
	notifReloadTitle: 'Темы обновлены',
	notifImportedTitle: 'Тема импортирована',
	notifSavedTitle: 'Тема сохранена',
	notifDeletedTitle: 'Тема удалена',
	notifOnlineWarnTitle: 'Некоторые онлайн-темы не загрузились',
	notifOnlineOkTitle: 'Онлайн-темы обновлены',
	notifErrorTitle: 'Ошибка работы с темами',
	desktopShortcutBtn: 'Ярлык на рабочий стол',
	notifShortcutDoneTitle: 'Ярлык создан на рабочем столе',
	presets: {
		default: 'По умолчанию',
		lavender: 'Пастельный лавандовый',
		amethyst: 'Королевский аметист',
		sakura: 'Сакура',
		cyan: 'Небесный голубой',
		emerald: 'Изумруд',
		amber: 'Янтарный',
	},
	radii: {
		sharp: 'Острые',
		default: 'Стандарт',
		rounded: 'Плавные',
		extra: 'Максимальные',
	},
}

const messagesEn = {
	accentTitle: 'Accent & Interface Customization',
	accentDesc: 'Override active theme accent color and corner roundness without editing CSS files.',
	accentColorLabel: 'Accent color',
	customColorBtn: 'Custom',
	resetBtn: 'Reset',
	radiusLabel: 'Corner roundness',
	customThemesTitle: 'Custom Themes (Vencord-style CSS)',
	customThemesDesc:
		'Load local .theme.css files with @name/@author headers, remote HTTPS stylesheets, or Quick CSS.',
	tabStudio: 'Studio & Wallpapers',
	tabInstalled: 'Installed',
	tabOnline: 'Online Themes',
	tabQuickCss: 'Quick CSS',
	createThemeBtn: 'Create Theme',
	importCssBtn: 'Import .css File',
	openFolderBtn: 'Open Themes Folder',
	reloadBtn: 'Reload Themes',
	themesDirLabel: 'Themes directory:',
	emptyThemes:
		'No .css theme files found yet. Create a starter theme, import a .theme.css file, or drop one in the folder and click Reload.',
	byPrefix: 'by',
	editCssBtn: 'Edit CSS',
	deleteBtn: 'Delete',
	onlineHeader: 'HTTPS theme links',
	onlineDesc:
		'Paste one direct https:// CSS URL per line (e.g., raw GitHub link). Only load stylesheets from trusted authors.',
	applyUrlsBtn: 'Apply & Reload URLs',
	failedPrefix: 'Failed:',
	activeLabel: 'Active',
	quickCssDesc: 'Changes written here apply immediately across the launcher and persist automatically.',
	docsHint: 'Reference documentation: docs-mylaris/themes.md',
	clearQuickCssBtn: 'Clear Quick CSS',
	createModalTitle: 'Create Custom Theme',
	themeNameLabel: 'Theme Name',
	authorLabel: 'Author',
	cancelBtn: 'Cancel',
	createEditBtn: 'Create & Edit',
	editPrefix: 'Edit',
	saveApplyBtn: 'Save & Apply',
	notifReloadTitle: 'Themes reloaded',
	notifImportedTitle: 'Theme imported',
	notifSavedTitle: 'Theme saved',
	notifDeletedTitle: 'Theme deleted',
	notifOnlineWarnTitle: 'Some online themes failed to load',
	notifOnlineOkTitle: 'Online themes updated',
	notifErrorTitle: 'Theme operation failed',
	desktopShortcutBtn: 'Create Desktop Shortcut',
	notifShortcutDoneTitle: 'Desktop shortcut created',
	presets: {
		default: 'Theme Default',
		lavender: 'Pastel Lavender',
		amethyst: 'Royal Amethyst',
		sakura: 'Sakura Pink',
		cyan: 'Sky Cyan',
		emerald: 'Emerald',
		amber: 'Amber Gold',
	},
	radii: {
		sharp: 'Sharp',
		default: 'Default',
		rounded: 'Rounded',
		extra: 'Extra Rounded',
	},
}

const m = computed(() => (isRu.value ? messagesRu : messagesEn))

type SubTab = 'studio' | 'local' | 'online' | 'quickcss'
const activeTab = ref<SubTab>('local')

const accentPresets = computed(() => [
	{ label: m.value.presets.default, value: null, swatch: '' },
	{ label: m.value.presets.lavender, value: '#b98eff', swatch: '#b98eff' },
	{ label: m.value.presets.amethyst, value: '#a855f7', swatch: '#a855f7' },
	{ label: m.value.presets.sakura, value: '#f472b6', swatch: '#f472b6' },
	{ label: m.value.presets.cyan, value: '#38bdf8', swatch: '#38bdf8' },
	{ label: m.value.presets.emerald, value: '#1bd96a', swatch: '#1bd96a' },
	{ label: m.value.presets.amber, value: '#f59e0b', swatch: '#f59e0b' },
])

const radiusOptions = computed(() => [
	{ label: m.value.radii.sharp, scale: 0.35 },
	{ label: m.value.radii.default, scale: 1 },
	{ label: m.value.radii.rounded, scale: 1.35 },
	{ label: m.value.radii.extra, scale: 1.75 },
])

const customColorPicker = computed({
	get: () => customThemes.accentOverride ?? '#b98eff',
	set: (val: string) => {
		customThemes.accentOverride = val
	},
})

const onlineUrlsText = ref(customThemes.onlineUrls.join('\n'))
watch(
	() => customThemes.onlineUrls,
	(urls) => {
		const joined = urls.join('\n')
		if (onlineUrlsText.value.trim() !== joined.trim()) {
			onlineUrlsText.value = joined
		}
	},
)

const fileInputRef = ref<HTMLInputElement | null>(null)
const editorModalRef = ref<InstanceType<typeof NewModal> | null>(null)
const editingFileName = ref('')
const editingContent = ref('')
const editingIsNew = ref(false)
const newThemeName = ref('')
const newThemeAuthor = ref('')
const showCreateModal = ref<InstanceType<typeof NewModal> | null>(null)
const creatingShortcut = ref(false)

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
		reportThemeError(error)
	} finally {
		creatingShortcut.value = false
	}
}

onMounted(() => {
	void customThemes.initCustomThemes()
})

function reportThemeError(error: unknown) {
	addNotification({
		title: m.value.notifErrorTitle,
		text: error instanceof Error ? error.message : String(error),
		type: 'error',
	})
}

async function handleReloadLocal() {
	try {
		await customThemes.refreshLocalThemes()
		addNotification({
			title: m.value.notifReloadTitle,
			text: isRu.value
				? `Загружено тем: ${customThemes.localThemes.length}.`
				: `Loaded ${customThemes.localThemes.length} theme file(s).`,
			type: 'success',
		})
	} catch (error) {
		reportThemeError(error)
	}
}

async function handleOpenFolder() {
	try {
		await customThemes.openFolder()
	} catch (error) {
		reportThemeError(error)
	}
}

function triggerFileImport() {
	fileInputRef.value?.click()
}

async function handleFileSelected(event: Event) {
	const input = event.target as HTMLInputElement
	const files = input.files
	if (!files || files.length === 0) return

	try {
		for (const file of Array.from(files)) {
			const saved = await customThemes.importThemeFromDisk(file)
			addNotification({
				title: m.value.notifImportedTitle,
				text: isRu.value ? `${saved} добавлена и включена.` : `${saved} has been added and enabled.`,
				type: 'success',
			})
		}
	} catch (error) {
		reportThemeError(error)
	} finally {
		input.value = ''
	}
}

function openCreateThemeDialog() {
	newThemeName.value = ''
	newThemeAuthor.value = ''
	showCreateModal.value?.show()
}

async function handleCreateTheme() {
	try {
		const created = await customThemes.createStarterTheme(
			newThemeName.value || 'My Custom Theme',
			newThemeAuthor.value || 'Mylaris User',
		)
		showCreateModal.value?.hide()
		openThemeEditor(created)
	} catch (error) {
		reportThemeError(error)
	}
}

function openThemeEditor(theme: ParsedThemeFile) {
	editingFileName.value = theme.file_name
	editingContent.value = theme.content
	editingIsNew.value = false
	editorModalRef.value?.show()
}

async function handleSaveEditedTheme() {
	try {
		await customThemes.saveTheme(editingFileName.value, editingContent.value)
		editorModalRef.value?.hide()
		addNotification({
			title: m.value.notifSavedTitle,
			text: editingFileName.value,
			type: 'success',
		})
	} catch (error) {
		reportThemeError(error)
	}
}

async function handleDeleteTheme(fileName: string) {
	try {
		await customThemes.removeTheme(fileName)
		addNotification({
			title: m.value.notifDeletedTitle,
			text: fileName,
			type: 'info',
		})
	} catch (error) {
		reportThemeError(error)
	}
}

async function handleApplyOnlineUrls() {
	try {
		const urls = onlineUrlsText.value
			.split(/\r?\n/)
			.map((line) => line.trim())
			.filter((line) => line.length > 0)
		await customThemes.reloadOnlineThemes(urls)
		const failed = customThemes.onlineThemes.filter((entry) => entry.error)
		if (failed.length > 0) {
			addNotification({
				title: m.value.notifOnlineWarnTitle,
				text: failed.map((entry) => `${entry.url}: ${entry.error}`).join('\n'),
				type: 'warning',
			})
		} else {
			addNotification({
				title: m.value.notifOnlineOkTitle,
				text: isRu.value
					? `Применено удаленных тем: ${customThemes.onlineThemes.length}.`
					: `Applied ${customThemes.onlineThemes.length} remote theme(s).`,
				type: 'success',
			})
		}
	} catch (error) {
		reportThemeError(error)
	}
}

function isThemeEnabled(fileName: string): boolean {
	return customThemes.enabledFiles.includes(fileName)
}
</script>

<template>
	<div class="flex flex-col gap-8">
		<!-- Accent & Interface Customization -->
		<section class="flex flex-col gap-4">
			<div class="flex flex-wrap items-center justify-between gap-3">
				<div class="flex flex-col gap-1">
					<h2 class="m-0 flex items-center gap-2 text-xl font-semibold text-contrast">
						<PaletteIcon class="size-5 text-brand" aria-hidden="true" />
						{{ m.accentTitle }}
					</h2>
					<p class="m-0 text-secondary">{{ m.accentDesc }}</p>
				</div>
				<Button
					size="sm"
					type="outlined"
					:loading="creatingShortcut"
					@click="handleCreateShortcut"
				>
					<ExternalIcon class="size-4" aria-hidden="true" />
					{{ m.desktopShortcutBtn }}
				</Button>
			</div>

			<div class="rounded-xl border border-solid border-surface-4 bg-surface-2 p-4 flex flex-col gap-4">
				<div class="flex flex-col gap-2">
					<span class="text-sm font-semibold text-contrast">{{ m.accentColorLabel }}</span>
					<div class="flex flex-wrap items-center gap-2">
						<button
							v-for="preset in accentPresets"
							:key="preset.label"
							type="button"
							class="inline-flex items-center gap-2 rounded-lg border border-solid px-3 py-1.5 text-sm font-medium transition-all duration-150 cursor-pointer"
							:class="
								customThemes.accentOverride === preset.value
									? 'border-brand bg-brand-highlight text-contrast'
									: 'border-surface-4 bg-surface-3 text-primary hover:bg-surface-4'
							"
							@click="customThemes.accentOverride = preset.value"
						>
							<span
								v-if="preset.swatch"
								class="inline-block size-3.5 rounded-full border border-solid border-white/20"
								:style="{ backgroundColor: preset.swatch }"
								aria-hidden="true"
							/>
							{{ preset.label }}
						</button>
						<label
							class="inline-flex items-center gap-2 rounded-lg border border-solid border-surface-4 bg-surface-3 px-3 py-1.5 text-sm font-medium text-primary cursor-pointer hover:bg-surface-4 transition-colors"
						>
							<input
								v-model="customColorPicker"
								type="color"
								class="size-4 cursor-pointer border-0 bg-transparent p-0"
								:aria-label="m.customColorBtn"
							/>
							{{ m.customColorBtn }}
						</label>
						<Button
							v-if="customThemes.accentOverride"
							size="sm"
							type="outlined"
							@click="customThemes.accentOverride = null"
						>
							{{ m.resetBtn }}
						</Button>
					</div>
				</div>

				<div class="flex flex-col gap-2 border-0 border-t border-solid border-surface-4 pt-3">
					<span class="text-sm font-semibold text-contrast">{{ m.radiusLabel }}</span>
					<div class="flex flex-wrap items-center gap-2">
						<button
							v-for="option in radiusOptions"
							:key="option.label"
							type="button"
							class="rounded-lg border border-solid px-3 py-1.5 text-sm font-medium transition-all duration-150 cursor-pointer"
							:class="
								Math.abs(customThemes.borderRadiusScale - option.scale) < 0.01
									? 'border-brand bg-brand-highlight text-contrast'
									: 'border-surface-4 bg-surface-3 text-primary hover:bg-surface-4'
							"
							@click="customThemes.borderRadiusScale = option.scale"
						>
							{{ option.label }}
						</button>
					</div>
				</div>
			</div>
		</section>

		<!-- Vencord-style Custom Themes -->
		<section class="flex flex-col gap-4 border-0 border-t border-solid border-divider pt-6">
			<div class="flex flex-wrap items-center justify-between gap-3">
				<div class="flex flex-col gap-1">
					<h2 class="m-0 flex items-center gap-2 text-xl font-semibold text-contrast">
						<PaintbrushIcon class="size-5 text-brand" aria-hidden="true" />
						{{ m.customThemesTitle }}
					</h2>
					<p class="m-0 text-secondary">{{ m.customThemesDesc }}</p>
				</div>
				<div class="flex items-center gap-2 rounded-xl bg-surface-2 p-1 border border-solid border-surface-4">
					<button
						type="button"
						class="inline-flex items-center gap-1.5 rounded-lg border-0 px-3 py-1.5 text-sm font-medium cursor-pointer transition-all duration-150"
						:class="
							activeTab === 'studio'
								? 'bg-brand text-[--color-accent-contrast]'
								: 'bg-transparent text-secondary hover:text-contrast'
						"
						@click="activeTab = 'studio'"
					>
						<PaletteIcon class="size-4" aria-hidden="true" />
						{{ m.tabStudio }}
					</button>
					<button
						type="button"
						class="inline-flex items-center gap-1.5 rounded-lg border-0 px-3 py-1.5 text-sm font-medium cursor-pointer transition-all duration-150"
						:class="
							activeTab === 'local'
								? 'bg-brand text-[--color-accent-contrast]'
								: 'bg-transparent text-secondary hover:text-contrast'
						"
						@click="activeTab = 'local'"
					>
						<FileCodeIcon class="size-4" aria-hidden="true" />
						{{ m.tabInstalled }} ({{ customThemes.localThemes.length }})
					</button>
					<button
						type="button"
						class="inline-flex items-center gap-1.5 rounded-lg border-0 px-3 py-1.5 text-sm font-medium cursor-pointer transition-all duration-150"
						:class="
							activeTab === 'online'
								? 'bg-brand text-[--color-accent-contrast]'
								: 'bg-transparent text-secondary hover:text-contrast'
						"
						@click="activeTab = 'online'"
					>
						<GlobeIcon class="size-4" aria-hidden="true" />
						{{ m.tabOnline }}
					</button>
					<button
						type="button"
						class="inline-flex items-center gap-1.5 rounded-lg border-0 px-3 py-1.5 text-sm font-medium cursor-pointer transition-all duration-150"
						:class="
							activeTab === 'quickcss'
								? 'bg-brand text-[--color-accent-contrast]'
								: 'bg-transparent text-secondary hover:text-contrast'
						"
						@click="activeTab = 'quickcss'"
					>
						<CodeIcon class="size-4" aria-hidden="true" />
						{{ m.tabQuickCss }}
					</button>
				</div>
			</div>

			<Transition name="theme-fade" mode="out-in">
				<!-- Tab: Visual Theme Studio & Wallpapers -->
				<ThemeStudioPanel v-if="activeTab === 'studio'" key="studio" />

				<!-- Tab: Installed Local Themes -->
				<div v-else-if="activeTab === 'local'" key="local" class="flex flex-col gap-4">
					<div class="flex flex-wrap items-center gap-2">
						<Button size="sm" type="colored" color="brand" @click="openCreateThemeDialog">
							<PlusIcon class="size-4" aria-hidden="true" />
							{{ m.createThemeBtn }}
						</Button>
						<Button size="sm" @click="triggerFileImport">
							<UploadIcon class="size-4" aria-hidden="true" />
							{{ m.importCssBtn }}
						</Button>
						<Button size="sm" @click="handleOpenFolder">
							<FolderOpenIcon class="size-4" aria-hidden="true" />
							{{ m.openFolderBtn }}
						</Button>
						<Button size="sm" :loading="customThemes.loading" @click="handleReloadLocal">
							<RefreshCwIcon class="size-4" aria-hidden="true" />
							{{ m.reloadBtn }}
						</Button>
						<input
							ref="fileInputRef"
							type="file"
							accept=".css"
							multiple
							class="hidden"
							@change="handleFileSelected"
						/>
					</div>

					<p v-if="customThemes.themesDir" class="m-0 text-xs text-secondary break-all">
						{{ m.themesDirLabel }} <code>{{ customThemes.themesDir }}</code>
					</p>

					<div
						v-if="customThemes.localThemes.length === 0"
						class="rounded-xl border border-dashed border-surface-5 bg-surface-2 p-6 text-center text-secondary"
					>
						{{ m.emptyThemes }}
					</div>

					<div v-else class="grid grid-cols-1 gap-3">
						<div
							v-for="theme in customThemes.localThemes"
							:key="theme.file_name"
							class="rounded-xl border border-solid bg-surface-2 p-4 flex flex-col gap-2 transition-colors"
							:class="isThemeEnabled(theme.file_name) ? 'border-brand' : 'border-surface-4'"
						>
							<div class="flex items-start justify-between gap-3">
								<div class="min-w-0 flex-1 flex flex-col gap-1">
									<div class="flex flex-wrap items-center gap-2">
										<span class="font-semibold text-base text-contrast">
											{{ theme.meta.name }}
										</span>
										<span class="rounded-md bg-surface-4 px-2 py-0.5 text-xs font-medium text-primary">
											v{{ theme.meta.version }}
										</span>
										<span class="text-xs text-secondary">
											{{ m.byPrefix }} {{ theme.meta.author }}
										</span>
									</div>
									<p v-if="theme.meta.description" class="m-0 text-sm text-secondary">
										{{ theme.meta.description }}
									</p>
									<span class="text-xs text-secondary opacity-75">
										{{ theme.file_name }}
									</span>
								</div>
								<div class="flex items-center gap-2 shrink-0">
									<Button size="sm" @click="openThemeEditor(theme)">
										<EditIcon class="size-4" aria-hidden="true" />
										{{ m.editCssBtn }}
									</Button>
									<Button
										size="sm"
										type="outlined"
										color="red"
										@click="handleDeleteTheme(theme.file_name)"
									>
										<TrashIcon class="size-4" aria-hidden="true" />
										{{ m.deleteBtn }}
									</Button>
									<Toggle
										:model-value="isThemeEnabled(theme.file_name)"
										:aria-label="theme.meta.name"
										@update:model-value="customThemes.toggleThemeFile(theme.file_name, $event)"
									/>
								</div>
							</div>
						</div>
					</div>
				</div>

				<!-- Tab: Online Themes -->
				<div v-else-if="activeTab === 'online'" key="online" class="flex flex-col gap-3">
					<Admonition type="info" :header="m.onlineHeader">
						{{ m.onlineDesc }}
					</Admonition>
					<Textarea
						v-model="onlineUrlsText"
						:rows="5"
						placeholder="https://raw.githubusercontent.com/username/repo/main/my-theme.theme.css"
						class="font-mono text-sm"
					/>
					<div class="flex items-center gap-2">
						<Button
							size="sm"
							type="colored"
							color="brand"
							:loading="customThemes.onlineLoading"
							@click="handleApplyOnlineUrls"
						>
							<RefreshCwIcon class="size-4" aria-hidden="true" />
							{{ m.applyUrlsBtn }}
						</Button>
					</div>
					<div v-if="customThemes.onlineThemes.length > 0" class="flex flex-col gap-2">
						<div
							v-for="entry in customThemes.onlineThemes"
							:key="entry.url"
							class="rounded-lg border border-solid border-surface-4 bg-surface-2 px-3 py-2 flex items-center justify-between gap-2 text-sm"
						>
							<div class="min-w-0">
								<div class="font-medium text-contrast truncate">{{ entry.meta.name }}</div>
								<div class="text-xs text-secondary truncate">{{ entry.url }}</div>
							</div>
							<span v-if="entry.error" class="text-xs font-medium text-[--color-red] shrink-0">
								{{ m.failedPrefix }} {{ entry.error }}
							</span>
							<span v-else class="text-xs font-medium text-[--color-green] shrink-0">
								{{ m.activeLabel }}
							</span>
						</div>
					</div>
				</div>

				<!-- Tab: Quick CSS -->
				<div v-else key="quickcss" class="flex flex-col gap-3">
					<p class="m-0 text-sm text-secondary">{{ m.quickCssDesc }}</p>
					<Textarea
						v-model="customThemes.quickCss"
						:rows="10"
						placeholder=":root {&#10;  --color-brand: #b98eff;&#10;}"
						class="font-mono text-sm"
					/>
					<div class="flex items-center justify-between gap-2">
						<span class="text-xs text-secondary">{{ m.docsHint }}</span>
						<Button
							size="sm"
							type="outlined"
							color="red"
							:disabled="!customThemes.quickCss.trim()"
							@click="customThemes.quickCss = ''"
						>
							{{ m.clearQuickCssBtn }}
						</Button>
					</div>
				</div>
			</Transition>
		</section>

		<!-- Create Theme Modal -->
		<NewModal ref="showCreateModal" :header="m.createModalTitle">
			<div class="flex flex-col gap-4 min-w-[380px]">
				<div class="flex flex-col gap-1.5">
					<label class="text-sm font-semibold text-contrast">{{ m.themeNameLabel }}</label>
					<Input v-model="newThemeName" placeholder="Lavender Glass" />
				</div>
				<div class="flex flex-col gap-1.5">
					<label class="text-sm font-semibold text-contrast">{{ m.authorLabel }}</label>
					<Input v-model="newThemeAuthor" placeholder="Mylaris User" />
				</div>
				<div class="flex justify-end gap-2 pt-2">
					<Button @click="showCreateModal?.hide()">{{ m.cancelBtn }}</Button>
					<Button type="colored" color="brand" @click="handleCreateTheme">
						{{ m.createEditBtn }}
					</Button>
				</div>
			</div>
		</NewModal>

		<!-- Edit Theme CSS Modal -->
		<NewModal ref="editorModalRef" :header="`${m.editPrefix}: ${editingFileName}`" max-width="760px">
			<div class="flex flex-col gap-4 w-full min-w-[520px]">
				<Textarea v-model="editingContent" :rows="18" class="font-mono text-sm" />
				<div class="flex justify-end gap-2">
					<Button @click="editorModalRef?.hide()">{{ m.cancelBtn }}</Button>
					<Button type="colored" color="brand" @click="handleSaveEditedTheme">
						{{ m.saveApplyBtn }}
					</Button>
				</div>
			</div>
		</NewModal>
	</div>
</template>

<style scoped>
.theme-fade-enter-active,
.theme-fade-leave-active {
	transition:
		opacity 0.18s ease,
		transform 0.18s ease;
}

.theme-fade-enter-from,
.theme-fade-leave-to {
	opacity: 0;
	transform: translateY(4px);
}
</style>
