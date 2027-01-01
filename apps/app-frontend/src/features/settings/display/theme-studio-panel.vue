<script setup lang="ts">
import {
	CheckIcon,
	DownloadIcon,
	ImageIcon,
	PaletteIcon,
	RefreshCwIcon,
	TrashIcon,
	UploadIcon,
} from '@modrinth/assets'
import { Button, injectNotificationManager, Input, Toggle } from '@modrinth/ui'
import { open } from '@tauri-apps/plugin-dialog'
import { convertFileSrc } from '@tauri-apps/api/core'
import { computed, ref } from 'vue'

import {
	useCustomThemes,
	VISUAL_THEME_PALETTES,
	WALLPAPER_GRADIENT_PRESETS,
	type WallpaperMode,
} from '@/composables/use-custom-themes'
import i18n from '@/i18n.config'

const customThemes = useCustomThemes()
const { addNotification } = injectNotificationManager()

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

const vt = computed(() => customThemes.visualTheme)
const wp = computed(() => customThemes.wallpaperConfig)

const exportName = ref('My Studio Theme')
const exportAuthor = ref('Mylaris User')
const exporting = ref(false)
const importingWallpaper = ref(false)

const activeWallpaperUrl = computed(() => customThemes.activeWallpaperFile?.assetUrl ?? null)

const previewBackgroundStyle = computed(() => {
	if (wp.value.mode === 'gradient') {
		return {
			background: wp.value.gradientCss,
			filter: `blur(${Math.min(12, wp.value.blurPx)}px) saturate(${wp.value.saturation}%)`,
			transform: wp.value.blurPx > 0 ? 'scale(1.06)' : 'none',
		}
	}
	return {
		backgroundColor: vt.value.bgBase,
	}
})

const previewCardStyle = computed(() => {
	const op = wp.value.mode !== 'none' ? Math.min(vt.value.surfaceOpacity, wp.value.surfaceGlassOpacity) : vt.value.surfaceOpacity
	const r = `${(0.75 * vt.value.radiusScale).toFixed(2)}rem`
	return {
		backgroundColor: hexAlpha(vt.value.surfaceRaised, op),
		color: vt.value.textPrimary,
		borderRadius: r,
		borderColor: hexAlpha(vt.value.textContrast, 0.14),
	}
})

const previewControlStyle = computed(() => {
	const r = `${(0.55 * vt.value.radiusScale).toFixed(2)}rem`
	return {
		backgroundColor: hexAlpha(vt.value.surfaceControl, 0.92),
		color: vt.value.textContrast,
		borderRadius: r,
	}
})

const previewButtonStyle = computed(() => {
	const r = `${(0.55 * vt.value.radiusScale).toFixed(2)}rem`
	return {
		backgroundColor: vt.value.accent,
		color: '#14101f',
		borderRadius: r,
	}
})

function hexAlpha(hex: string, alpha: number): string {
	const cleaned = hex.trim().replace(/^#/, '')
	if (!/^[0-9a-fA-F]{6}$/.test(cleaned)) return hex
	const r = parseInt(cleaned.slice(0, 2), 16)
	const g = parseInt(cleaned.slice(2, 4), 16)
	const b = parseInt(cleaned.slice(4, 6), 16)
	return `rgba(${r}, ${g}, ${b}, ${alpha.toFixed(2)})`
}

function applyPalette(palette: (typeof VISUAL_THEME_PALETTES)[number]) {
	customThemes.visualTheme = {
		enabled: true,
		...palette.config,
	}
}

function setWallpaperMode(mode: WallpaperMode) {
	customThemes.wallpaperConfig.mode = mode
	if (mode === 'file' && !customThemes.wallpaperConfig.fileName && customThemes.wallpapers.length > 0) {
		customThemes.wallpaperConfig.fileName = customThemes.wallpapers[0].file_name
	}
}

function selectWallpaperFile(fileName: string) {
	customThemes.wallpaperConfig.mode = 'file'
	customThemes.wallpaperConfig.fileName = fileName
}

function formatBytes(bytes: number): string {
	if (bytes < 1024) return `${bytes} B`
	if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`
	return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}

async function handleImportWallpaper() {
	if (importingWallpaper.value) return
	importingWallpaper.value = true
	try {
		const selected = await open({
			multiple: false,
			directory: false,
			filters: [
				{
					name: 'Wallpapers (Images & Video)',
					extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif', 'webm', 'mp4'],
				},
			],
		})
		if (!selected || Array.isArray(selected)) return
		const imported = await customThemes.importWallpaper(selected)
		addNotification({
			title: isRu.value ? 'Обои добавлены' : 'Wallpaper imported',
			text: imported.file_name,
			type: 'success',
		})
	} catch (error) {
		addNotification({
			title: isRu.value ? 'Не удалось добавить обои' : 'Failed to import wallpaper',
			text: error instanceof Error ? error.message : String(error),
			type: 'error',
		})
	} finally {
		importingWallpaper.value = false
	}
}

async function handleDeleteWallpaper(fileName: string) {
	try {
		await customThemes.removeWallpaper(fileName)
		addNotification({
			title: isRu.value ? 'Обои удалены' : 'Wallpaper removed',
			text: fileName,
			type: 'success',
		})
	} catch (error) {
		addNotification({
			title: isRu.value ? 'Не удалось удалить обои' : 'Failed to remove wallpaper',
			text: error instanceof Error ? error.message : String(error),
			type: 'error',
		})
	}
}

async function handleExportTheme() {
	if (exporting.value) return
	exporting.value = true
	try {
		const savedName = await customThemes.exportVisualThemeToFile(
			exportName.value,
			exportAuthor.value,
		)
		addNotification({
			title: isRu.value ? 'Тема сохранена в .theme.css' : 'Theme exported to .theme.css',
			text: savedName,
			type: 'success',
		})
	} catch (error) {
		addNotification({
			title: isRu.value ? 'Ошибка экспорта темы' : 'Failed to export theme',
			text: error instanceof Error ? error.message : String(error),
			type: 'error',
		})
	} finally {
		exporting.value = false
	}
}
</script>

<template>
	<div class="flex flex-col gap-6">
		<!-- Section 1: Visual Theme Editor with Live Preview -->
		<section class="flex flex-col gap-4 rounded-xl border border-solid border-surface-4 bg-surface-2 p-4">
			<div class="flex flex-wrap items-center justify-between gap-3">
				<div class="flex flex-col gap-0.5">
					<h3 class="m-0 flex items-center gap-2 text-base font-semibold text-contrast">
						<PaletteIcon class="size-4 text-brand" aria-hidden="true" />
						{{ isRu ? 'Визуальный редактор темы' : 'Visual Theme Editor' }}
					</h3>
					<p class="m-0 text-xs text-secondary">
						{{
							isRu
								? 'Настройте палитру, прозрачность панелей и скругление с мгновенным предпросмотром и экспортом в .theme.css.'
								: 'Customize palette, panel opacity, and corner radius with live preview and .theme.css export.'
						}}
					</p>
				</div>
				<div class="flex items-center gap-2">
					<span class="text-xs font-medium text-secondary">
						{{ isRu ? 'Применять к лаунчеру' : 'Apply live' }}
					</span>
					<Toggle
						:model-value="vt.enabled"
						:aria-label="isRu ? 'Включить визуальный редактор' : 'Enable visual editor'"
						@update:model-value="customThemes.visualTheme.enabled = $event"
					/>
				</div>
			</div>

			<!-- Quick palette presets -->
			<div class="flex flex-wrap items-center gap-2">
				<span class="text-xs font-medium text-secondary">
					{{ isRu ? 'Палитры:' : 'Palettes:' }}
				</span>
				<button
					v-for="palette in VISUAL_THEME_PALETTES"
					:key="palette.id"
					type="button"
					class="inline-flex items-center gap-1.5 rounded-lg border border-solid border-surface-4 bg-surface-3 px-2.5 py-1 text-xs font-medium text-primary transition-colors hover:border-brand hover:bg-surface-4 cursor-pointer"
					@click="applyPalette(palette)"
				>
					<span
						class="size-3 rounded-full border border-white/20"
						:style="{ backgroundColor: palette.config.accent }"
					/>
					{{ palette.name }}
				</button>
			</div>

			<div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
				<!-- Controls -->
				<div class="flex flex-col gap-3">
					<div class="grid grid-cols-2 gap-2.5 sm:grid-cols-3">
						<label class="flex flex-col gap-1 text-xs text-secondary">
							<span>{{ isRu ? 'Акцент' : 'Accent' }}</span>
							<div class="flex items-center gap-2 rounded-lg border border-solid border-surface-4 bg-surface-3 px-2 py-1.5">
								<input
									v-model="customThemes.visualTheme.accent"
									type="color"
									class="size-5 cursor-pointer border-0 bg-transparent p-0"
								/>
								<code class="text-[11px] text-contrast">{{ vt.accent }}</code>
							</div>
						</label>
						<label class="flex flex-col gap-1 text-xs text-secondary">
							<span>{{ isRu ? 'Фон' : 'Base BG' }}</span>
							<div class="flex items-center gap-2 rounded-lg border border-solid border-surface-4 bg-surface-3 px-2 py-1.5">
								<input
									v-model="customThemes.visualTheme.bgBase"
									type="color"
									class="size-5 cursor-pointer border-0 bg-transparent p-0"
								/>
								<code class="text-[11px] text-contrast">{{ vt.bgBase }}</code>
							</div>
						</label>
						<label class="flex flex-col gap-1 text-xs text-secondary">
							<span>{{ isRu ? 'Карточки' : 'Cards' }}</span>
							<div class="flex items-center gap-2 rounded-lg border border-solid border-surface-4 bg-surface-3 px-2 py-1.5">
								<input
									v-model="customThemes.visualTheme.surfaceRaised"
									type="color"
									class="size-5 cursor-pointer border-0 bg-transparent p-0"
								/>
								<code class="text-[11px] text-contrast">{{ vt.surfaceRaised }}</code>
							</div>
						</label>
						<label class="flex flex-col gap-1 text-xs text-secondary">
							<span>{{ isRu ? 'Контролы' : 'Controls' }}</span>
							<div class="flex items-center gap-2 rounded-lg border border-solid border-surface-4 bg-surface-3 px-2 py-1.5">
								<input
									v-model="customThemes.visualTheme.surfaceControl"
									type="color"
									class="size-5 cursor-pointer border-0 bg-transparent p-0"
								/>
								<code class="text-[11px] text-contrast">{{ vt.surfaceControl }}</code>
							</div>
						</label>
						<label class="flex flex-col gap-1 text-xs text-secondary">
							<span>{{ isRu ? 'Основной текст' : 'Text' }}</span>
							<div class="flex items-center gap-2 rounded-lg border border-solid border-surface-4 bg-surface-3 px-2 py-1.5">
								<input
									v-model="customThemes.visualTheme.textPrimary"
									type="color"
									class="size-5 cursor-pointer border-0 bg-transparent p-0"
								/>
								<code class="text-[11px] text-contrast">{{ vt.textPrimary }}</code>
							</div>
						</label>
						<label class="flex flex-col gap-1 text-xs text-secondary">
							<span>{{ isRu ? 'Заголовки' : 'Contrast' }}</span>
							<div class="flex items-center gap-2 rounded-lg border border-solid border-surface-4 bg-surface-3 px-2 py-1.5">
								<input
									v-model="customThemes.visualTheme.textContrast"
									type="color"
									class="size-5 cursor-pointer border-0 bg-transparent p-0"
								/>
								<code class="text-[11px] text-contrast">{{ vt.textContrast }}</code>
							</div>
						</label>
					</div>

					<label class="flex flex-col gap-1 text-xs text-secondary">
						<div class="flex justify-between">
							<span>{{ isRu ? 'Непрозрачность поверхностей' : 'Surface opacity' }}</span>
							<span class="font-semibold text-contrast">{{ Math.round(vt.surfaceOpacity * 100) }}%</span>
						</div>
						<input
							v-model.number="customThemes.visualTheme.surfaceOpacity"
							type="range"
							min="0.45"
							max="1"
							step="0.01"
							class="w-full accent-[--color-brand]"
						/>
					</label>

					<label class="flex flex-col gap-1 text-xs text-secondary">
						<div class="flex justify-between">
							<span>{{ isRu ? 'Скругление углов' : 'Corner radius scale' }}</span>
							<span class="font-semibold text-contrast">{{ vt.radiusScale.toFixed(2) }}x</span>
						</div>
						<input
							v-model.number="customThemes.visualTheme.radiusScale"
							type="range"
							min="0.25"
							max="1.75"
							step="0.05"
							class="w-full accent-[--color-brand]"
						/>
					</label>
				</div>

				<!-- Live Mini-Preview -->
				<div class="relative min-h-[190px] overflow-hidden rounded-xl border border-solid border-surface-4">
					<div
						v-if="wp.mode === 'file' && activeWallpaperUrl"
						class="absolute inset-0"
					>
						<video
							v-if="customThemes.activeWallpaperFile?.media_type === 'video'"
							:src="activeWallpaperUrl"
							class="h-full w-full object-cover"
							:style="{
								filter: `blur(${Math.min(12, wp.blurPx)}px) saturate(${wp.saturation}%)`,
								transform: wp.blurPx > 0 ? 'scale(1.06)' : 'none',
							}"
							autoplay
							loop
							muted
							playsinline
						/>
						<img
							v-else
							:src="activeWallpaperUrl"
							class="h-full w-full object-cover"
							:style="{
								filter: `blur(${Math.min(12, wp.blurPx)}px) saturate(${wp.saturation}%)`,
								transform: wp.blurPx > 0 ? 'scale(1.06)' : 'none',
							}"
							alt=""
						/>
					</div>
					<div
						v-else
						class="absolute inset-0"
						:style="previewBackgroundStyle"
					/>
					<div
						v-if="wp.mode !== 'none'"
						class="absolute inset-0"
						:style="{ backgroundColor: `rgba(8, 6, 14, ${wp.dimOpacity.toFixed(2)})` }"
					/>

					<div class="relative z-10 flex h-full flex-col justify-between gap-3 p-3.5">
						<div class="flex items-center justify-between gap-2">
							<span class="rounded-md bg-black/35 px-2 py-0.5 text-[11px] font-medium text-white backdrop-blur-sm">
								{{ isRu ? 'Живой предпросмотр' : 'Live Preview' }}
							</span>
							<span class="text-[11px] font-medium text-white/80">
								Mylaris Launcher
							</span>
						</div>

						<div
							class="flex flex-col gap-2.5 border border-solid p-3 backdrop-blur-sm"
							:style="previewCardStyle"
						>
							<div class="flex items-center justify-between gap-2">
								<div>
									<div class="text-sm font-bold" :style="{ color: vt.textContrast }">
										Survival Fabric 1.21
									</div>
									<div class="text-[11px] opacity-80">
										{{ isRu ? '86 модов установлено' : '86 mods installed' }}
									</div>
								</div>
								<span
									class="px-3 py-1 text-xs font-semibold"
									:style="previewButtonStyle"
								>
									{{ isRu ? 'Играть' : 'Play' }}
								</span>
							</div>
							<div class="flex items-center gap-2">
								<span class="px-2 py-0.5 text-[11px] font-medium" :style="previewControlStyle">
									Modrinth
								</span>
								<span class="px-2 py-0.5 text-[11px] font-medium" :style="previewControlStyle">
									CurseForge
								</span>
							</div>
						</div>
					</div>
				</div>
			</div>

			<!-- Export row -->
			<div class="flex flex-wrap items-end gap-2 border-0 border-t border-solid border-surface-4 pt-3">
				<div class="flex flex-col gap-1">
					<label class="text-xs text-secondary">{{ isRu ? 'Название файла' : 'Theme name' }}</label>
					<Input v-model="exportName" placeholder="My Studio Theme" />
				</div>
				<div class="flex flex-col gap-1">
					<label class="text-xs text-secondary">{{ isRu ? 'Автор' : 'Author' }}</label>
					<Input v-model="exportAuthor" placeholder="Mylaris User" />
				</div>
				<Button
					size="sm"
					type="colored"
					color="brand"
					:loading="exporting"
					@click="handleExportTheme"
				>
					<DownloadIcon class="size-4" aria-hidden="true" />
					{{ isRu ? 'Экспорт в .theme.css' : 'Export .theme.css' }}
				</Button>
				<Button size="sm" type="outlined" @click="customThemes.resetVisualTheme()">
					{{ isRu ? 'Сбросить цвета' : 'Reset colors' }}
				</Button>
			</div>
		</section>

		<!-- Section 2: Custom Wallpapers & Gradients -->
		<section class="flex flex-col gap-4 rounded-xl border border-solid border-surface-4 bg-surface-2 p-4">
			<div class="flex flex-wrap items-center justify-between gap-3">
				<div class="flex flex-col gap-0.5">
					<h3 class="m-0 flex items-center gap-2 text-base font-semibold text-contrast">
						<ImageIcon class="size-4 text-brand" aria-hidden="true" />
						{{ isRu ? 'Пользовательские обои и фоны' : 'Custom Wallpapers & Backgrounds' }}
					</h3>
					<p class="m-0 text-xs text-secondary">
						{{
							isRu
								? 'Поддерживаются PNG, JPG, WebP, GIF, WebM, MP4 (до 50 MB) и градиенты. Файлы хранятся в папке themes/wallpapers.'
								: 'Supports PNG, JPG, WebP, GIF, WebM, MP4 (up to 50 MB) and CSS gradients. Stored inside themes/wallpapers.'
						}}
					</p>
				</div>
				<Button size="sm" type="outlined" @click="customThemes.resetWallpaper()">
					{{ isRu ? 'Сбросить фон' : 'Reset background' }}
				</Button>
			</div>

			<!-- Mode selector -->
			<div class="flex flex-wrap items-center gap-2">
				<button
					type="button"
					class="rounded-lg border border-solid px-3 py-1.5 text-xs font-medium transition-colors cursor-pointer"
					:class="
						wp.mode === 'none'
							? 'border-brand bg-brand-highlight text-contrast'
							: 'border-surface-4 bg-surface-3 text-primary hover:bg-surface-4'
					"
					@click="setWallpaperMode('none')"
				>
					{{ isRu ? 'Выключены' : 'None' }}
				</button>
				<button
					type="button"
					class="rounded-lg border border-solid px-3 py-1.5 text-xs font-medium transition-colors cursor-pointer"
					:class="
						wp.mode === 'gradient'
							? 'border-brand bg-brand-highlight text-contrast'
							: 'border-surface-4 bg-surface-3 text-primary hover:bg-surface-4'
					"
					@click="setWallpaperMode('gradient')"
				>
					{{ isRu ? 'Градиент' : 'Gradient' }}
				</button>
				<button
					type="button"
					class="rounded-lg border border-solid px-3 py-1.5 text-xs font-medium transition-colors cursor-pointer"
					:class="
						wp.mode === 'file'
							? 'border-brand bg-brand-highlight text-contrast'
							: 'border-surface-4 bg-surface-3 text-primary hover:bg-surface-4'
					"
					@click="setWallpaperMode('file')"
				>
					{{ isRu ? 'Медиафайл (PNG/GIF/WebM/MP4)' : 'Media File (PNG/GIF/WebM/MP4)' }}
				</button>
			</div>

			<!-- Gradient options -->
			<div v-if="wp.mode === 'gradient'" class="flex flex-col gap-3">
				<div class="grid grid-cols-2 gap-2 sm:grid-cols-3 md:grid-cols-5">
					<button
						v-for="preset in WALLPAPER_GRADIENT_PRESETS"
						:key="preset.id"
						type="button"
						class="flex flex-col overflow-hidden rounded-lg border border-solid text-left transition-all cursor-pointer"
						:class="
							wp.gradientCss === preset.css
								? 'border-brand ring-1 ring-brand'
								: 'border-surface-4 hover:border-surface-5'
						"
						@click="customThemes.wallpaperConfig.gradientCss = preset.css"
					>
						<div class="h-12 w-full" :style="{ background: preset.css }" />
						<span class="bg-surface-3 px-2 py-1 text-[11px] font-medium text-contrast truncate">
							{{ isRu ? preset.labelRu : preset.labelEn }}
						</span>
					</button>
				</div>
				<div class="flex flex-col gap-1">
					<label class="text-xs text-secondary">{{ isRu ? 'Свой CSS-градиент' : 'Custom CSS gradient' }}</label>
					<Input
						v-model="customThemes.wallpaperConfig.gradientCss"
						class="font-mono text-xs"
						placeholder="linear-gradient(135deg, #2b1235 0%, #1c1026 100%)"
					/>
				</div>
			</div>

			<!-- Media file gallery -->
			<div v-if="wp.mode === 'file'" class="flex flex-col gap-3">
				<div class="flex flex-wrap items-center gap-2">
					<Button
						size="sm"
						type="colored"
						color="brand"
						:loading="importingWallpaper"
						@click="handleImportWallpaper"
					>
						<UploadIcon class="size-4" aria-hidden="true" />
						{{ isRu ? 'Импортировать файл...' : 'Import Media...' }}
					</Button>
					<Button
						size="sm"
						:loading="customThemes.wallpapersLoading"
						@click="customThemes.refreshWallpapers()"
					>
						<RefreshCwIcon class="size-4" aria-hidden="true" />
						{{ isRu ? 'Обновить список' : 'Reload list' }}
					</Button>
				</div>

				<div
					v-if="customThemes.wallpapers.length === 0"
					class="rounded-lg border border-dashed border-surface-5 bg-surface-3/40 p-4 text-center text-xs text-secondary"
				>
					{{
						isRu
							? 'Пока нет загруженных обоев. Нажмите «Импортировать файл...», чтобы выбрать изображение, GIF или видео.'
							: 'No wallpapers imported yet. Click "Import Media..." to select an image, GIF, or video.'
					}}
				</div>

				<div v-else class="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-4">
					<div
						v-for="item in customThemes.wallpapers"
						:key="item.file_name"
						class="group relative flex flex-col overflow-hidden rounded-lg border border-solid bg-surface-3 transition-colors"
						:class="
							wp.fileName === item.file_name
								? 'border-brand ring-1 ring-brand'
								: 'border-surface-4 hover:border-surface-5'
						"
					>
						<button
							type="button"
							class="relative h-24 w-full border-0 bg-bg p-0 cursor-pointer overflow-hidden"
							@click="selectWallpaperFile(item.file_name)"
						>
							<video
								v-if="item.media_type === 'video'"
								:src="convertFileSrc(item.file_path)"
								class="h-full w-full object-cover"
								muted
								loop
								playsinline
							/>
							<img
								v-else
								:src="convertFileSrc(item.file_path)"
								class="h-full w-full object-cover"
								:alt="item.file_name"
							/>
							<span
								v-if="item.media_type === 'video'"
								class="absolute bottom-1 left-1 rounded bg-black/70 px-1.5 py-0.5 text-[10px] font-semibold uppercase text-white"
							>
								VIDEO
							</span>
							<span
								v-if="wp.fileName === item.file_name"
								class="absolute top-1 right-1 flex size-5 items-center justify-center rounded-full bg-brand text-[--color-accent-contrast]"
							>
								<CheckIcon class="size-3.5" aria-hidden="true" />
							</span>
						</button>
						<div class="flex items-center justify-between gap-1 px-2 py-1.5">
							<div class="min-w-0">
								<div class="truncate text-[11px] font-medium text-contrast">{{ item.file_name }}</div>
								<div class="text-[10px] text-secondary">{{ formatBytes(item.size_bytes) }}</div>
							</div>
							<button
								type="button"
								class="rounded border-0 bg-transparent p-1 text-secondary hover:bg-red/15 hover:text-red cursor-pointer"
								:aria-label="isRu ? 'Удалить обои' : 'Delete wallpaper'"
								@click="handleDeleteWallpaper(item.file_name)"
							>
								<TrashIcon class="size-3.5" aria-hidden="true" />
							</button>
						</div>
					</div>
				</div>
			</div>

			<!-- Adjustment sliders -->
			<div
				v-if="wp.mode !== 'none'"
				class="grid grid-cols-1 gap-3 border-0 border-t border-solid border-surface-4 pt-3 sm:grid-cols-2"
			>
				<label class="flex flex-col gap-1 text-xs text-secondary">
					<div class="flex justify-between">
						<span>{{ isRu ? 'Размытие (Blur)' : 'Blur' }}</span>
						<span class="font-semibold text-contrast">{{ wp.blurPx }} px</span>
					</div>
					<input
						v-model.number="customThemes.wallpaperConfig.blurPx"
						type="range"
						min="0"
						max="24"
						step="1"
						class="w-full accent-[--color-brand]"
					/>
				</label>

				<label class="flex flex-col gap-1 text-xs text-secondary">
					<div class="flex justify-between">
						<span>{{ isRu ? 'Затемнение фона' : 'Dimming overlay' }}</span>
						<span class="font-semibold text-contrast">{{ Math.round(wp.dimOpacity * 100) }}%</span>
					</div>
					<input
						v-model.number="customThemes.wallpaperConfig.dimOpacity"
						type="range"
						min="0"
						max="0.85"
						step="0.01"
						class="w-full accent-[--color-brand]"
					/>
				</label>

				<label class="flex flex-col gap-1 text-xs text-secondary">
					<div class="flex justify-between">
						<span>{{ isRu ? 'Непрозрачность панелей поверх обоев' : 'Panel glass opacity' }}</span>
						<span class="font-semibold text-contrast">{{ Math.round(wp.surfaceGlassOpacity * 100) }}%</span>
					</div>
					<input
						v-model.number="customThemes.wallpaperConfig.surfaceGlassOpacity"
						type="range"
						min="0.55"
						max="0.98"
						step="0.01"
						class="w-full accent-[--color-brand]"
					/>
				</label>

				<label class="flex flex-col gap-1 text-xs text-secondary">
					<div class="flex justify-between">
						<span>{{ isRu ? 'Насыщенность' : 'Saturation' }}</span>
						<span class="font-semibold text-contrast">{{ wp.saturation }}%</span>
					</div>
					<input
						v-model.number="customThemes.wallpaperConfig.saturation"
						type="range"
						min="50"
						max="160"
						step="5"
						class="w-full accent-[--color-brand]"
					/>
				</label>
			</div>
		</section>
	</div>
</template>
