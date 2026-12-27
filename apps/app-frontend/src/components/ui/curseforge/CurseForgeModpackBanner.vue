<template>
	<div v-if="link" class="flex flex-col gap-3">
		<!-- Active update progress card -->
		<div
			v-if="updating"
			class="rounded-xl border border-solid border-brand/60 bg-bg-raised px-4 py-3 flex flex-col gap-2.5 shadow-sm"
		>
			<div class="flex items-center justify-between gap-3">
				<div class="flex items-center gap-3 min-w-0">
					<Avatar
						v-if="link.logoUrl"
						:src="link.logoUrl"
						:alt="link.modName"
						size="36px"
						class="shrink-0"
					/>
					<CurseForgeIcon v-else class="size-6 text-brand shrink-0" aria-hidden="true" />
					<div class="min-w-0">
						<div class="text-sm font-semibold text-contrast truncate">
							{{ m.updatingTitle }}: {{ link.modName }}
						</div>
						<div class="text-xs text-secondary truncate">
							{{ progressStageLabel }}
							<template v-if="progressEvent && progressEvent.total > 0">
								({{ progressEvent.current }} / {{ progressEvent.total }})
							</template>
						</div>
					</div>
				</div>
				<span class="text-xs font-semibold text-brand shrink-0">
					{{ Math.round((progressEvent?.progress ?? 0.05) * 100) }}%
				</span>
			</div>
			<div class="h-1.5 w-full overflow-hidden rounded-full bg-surface-4">
				<div
					class="h-full rounded-full bg-brand transition-all duration-200"
					:style="{ width: `${Math.max(4, Math.round((progressEvent?.progress ?? 0.05) * 100))}%` }"
				/>
			</div>
		</div>

		<!-- Update available banner -->
		<div
			v-else-if="updateInfo?.updateAvailable && updateInfo.latestFile"
			class="rounded-xl border border-solid border-brand/60 bg-bg-raised px-4 py-3 flex flex-wrap items-center justify-between gap-3 shadow-sm"
		>
			<div class="flex items-center gap-3 min-w-0 flex-1">
				<Avatar
					v-if="link.logoUrl"
					:src="link.logoUrl"
					:alt="link.modName"
					size="40px"
					class="shrink-0"
				/>
				<CurseForgeIcon v-else class="size-7 text-brand shrink-0" aria-hidden="true" />
				<div class="min-w-0 flex-1">
					<div class="flex flex-wrap items-center gap-2">
						<span class="font-semibold text-sm text-contrast truncate">
							{{ link.modName }}
						</span>
						<span class="rounded-full bg-brand-highlight px-2.5 py-0.5 text-xs font-semibold text-brand">
							{{ m.updateAvailableBadge }}
							<template v-if="updateInfo.newerCount > 1">
								(+{{ updateInfo.newerCount }})
							</template>
						</span>
					</div>
					<div class="text-xs text-secondary mt-0.5 truncate">
						{{ link.fileDisplayName || link.fileName }}
						→
						<span class="font-medium text-contrast">
							{{ updateInfo.latestFile.displayName || updateInfo.latestFile.fileName }}
						</span>
					</div>
				</div>
			</div>

			<div class="flex flex-wrap items-center gap-2 shrink-0">
				<Button
					size="sm"
					type="colored"
					color="brand"
					:disabled="offline || isBusy"
					@click="startUpdate(updateInfo.latestFile.id)"
				>
					<DownloadIcon class="size-4" aria-hidden="true" />
					{{ m.updateNowBtn }}
				</Button>
				<Button
					size="sm"
					type="outlined"
					:disabled="offline || isBusy"
					@click="openVersionsModal"
				>
					<HistoryIcon class="size-4" aria-hidden="true" />
					{{ m.versionsBtn }}
				</Button>
				<Button
					v-tooltip="m.checkUpdatesTooltip"
					size="sm"
					type="outlined"
					:loading="updateQuery.isFetching.value"
					:disabled="offline"
					@click="() => updateQuery.refetch()"
				>
					<RefreshCwIcon class="size-4" aria-hidden="true" />
				</Button>
				<Button
					v-if="link.websiteUrl"
					v-tooltip="m.openOnCfTooltip"
					size="sm"
					type="outlined"
					@click="openExternalPage(link.websiteUrl)"
				>
					<ExternalIcon class="size-4" aria-hidden="true" />
				</Button>
			</div>
		</div>

		<!-- Linked & up-to-date compact bar -->
		<div
			v-else
			class="rounded-xl border border-solid border-surface-4 bg-bg-raised px-4 py-2.5 flex flex-wrap items-center justify-between gap-3"
		>
			<div class="flex items-center gap-2.5 min-w-0 flex-1">
				<CurseForgeIcon class="size-4 text-brand shrink-0" aria-hidden="true" />
				<span class="text-sm font-medium text-contrast truncate">
					{{ link.modName }}
				</span>
				<span class="rounded-md bg-surface-3 px-2 py-0.5 text-xs text-secondary truncate max-w-[260px]">
					{{ link.fileDisplayName || link.fileName }}
				</span>
				<span
					v-if="updateQuery.isFetching.value"
					class="text-xs text-secondary shrink-0"
				>
					{{ m.checkingStatus }}
				</span>
				<span
					v-else-if="updateQuery.isError.value"
					class="text-xs text-[--color-orange] truncate"
					:title="updateErrorText"
				>
					{{ m.checkFailedStatus }}
				</span>
				<span
					v-else-if="updateInfo && !updateInfo.updateAvailable"
					class="text-xs text-green font-medium shrink-0"
				>
					{{ m.upToDateStatus }}
				</span>
			</div>

			<div class="flex flex-wrap items-center gap-1.5 shrink-0">
				<Button
					size="sm"
					type="outlined"
					:loading="updateQuery.isFetching.value"
					:disabled="offline || isBusy"
					@click="() => updateQuery.refetch()"
				>
					<RefreshCwIcon class="size-3.5" aria-hidden="true" />
					{{ m.checkBtn }}
				</Button>
				<Button
					size="sm"
					type="outlined"
					:disabled="offline || isBusy"
					@click="openVersionsModal"
				>
					<HistoryIcon class="size-3.5" aria-hidden="true" />
					{{ m.versionsBtn }}
				</Button>
				<Button
					v-tooltip="m.linkSettingsTooltip"
					size="sm"
					type="outlined"
					:disabled="isBusy"
					@click="emit('openLinkModal')"
				>
					<LinkIcon class="size-3.5" aria-hidden="true" />
				</Button>
				<Button
					v-if="link.websiteUrl"
					v-tooltip="m.openOnCfTooltip"
					size="sm"
					type="outlined"
					@click="openExternalPage(link.websiteUrl)"
				>
					<ExternalIcon class="size-3.5" aria-hidden="true" />
				</Button>
			</div>
		</div>

		<!-- Version picker modal -->
		<NewModal
			ref="versionsModalRef"
			:header="`${link.modName} — ${m.versionsModalHeader}`"
			max-width="680px"
		>
			<div class="flex flex-col gap-3 min-w-[320px] sm:min-w-[520px]">
				<p class="m-0 text-xs text-secondary">{{ m.versionsModalDesc }}</p>

				<div v-if="loadingModalFiles" class="py-8 flex justify-center">
					<LoadingIndicator />
				</div>
				<div v-else-if="modalFiles.length === 0" class="py-6 text-center text-sm text-secondary">
					{{ m.noVersionsFound }}
				</div>
				<div v-else class="flex flex-col gap-2 max-h-[380px] overflow-y-auto pr-1">
					<div
						v-for="file in modalFiles"
						:key="file.id"
						:class="[
							'rounded-xl border border-solid px-3.5 py-2.5 flex items-center justify-between gap-3',
							file.id === link.fileId
								? 'border-brand/60 bg-brand-highlight'
								: 'border-surface-4 bg-surface-2',
						]"
					>
						<div class="min-w-0 flex-1">
							<div class="flex flex-wrap items-center gap-2">
								<span class="font-medium text-sm text-contrast truncate">
									{{ file.displayName || file.fileName }}
								</span>
								<span
									class="rounded-md px-2 py-0.5 text-[11px] font-semibold shrink-0"
									:class="releaseTypeClass(file.releaseType)"
								>
									{{ releaseTypeLabel(file.releaseType) }}
								</span>
								<span
									v-if="file.id === link.fileId"
									class="rounded-md bg-surface-4 px-2 py-0.5 text-[11px] font-semibold text-contrast shrink-0"
								>
									{{ m.installedBadge }}
								</span>
							</div>
							<div class="text-xs text-secondary mt-1 flex flex-wrap gap-2">
								<span>{{ formatDate(file.fileDate) }}</span>
								<span v-if="file.gameVersions.length > 0">
									{{ file.gameVersions.slice(0, 6).join(', ') }}
								</span>
							</div>
						</div>
						<Button
							size="sm"
							:type="file.id === link.fileId ? 'outlined' : 'colored'"
							:color="file.id === link.fileId ? undefined : 'brand'"
							:disabled="isBusy"
							@click="selectVersionAndUpdate(file.id)"
						>
							<DownloadIcon class="size-4" aria-hidden="true" />
							{{ file.id === link.fileId ? m.reinstallBtn : m.installVersionBtn }}
						</Button>
					</div>
				</div>

				<div class="flex justify-end pt-2 border-0 border-t border-solid border-surface-4">
					<Button type="outlined" @click="versionsModalRef?.hide()">
						{{ m.closeBtn }}
					</Button>
				</div>
			</div>
		</NewModal>

		<!-- Blocked files modal -->
		<NewModal
			ref="blockedModalRef"
			:header="m.blockedTitle"
			max-width="640px"
			:on-hide="stopDownloadsWatcher"
		>
			<div class="flex flex-col gap-3 min-w-[320px] sm:min-w-[460px]">
				<Admonition type="warning" :header="m.blockedHeader">
					{{ blockedSummary }}
				</Admonition>
				<div class="rounded-xl border border-solid border-brand/50 bg-brand-highlight px-3.5 py-2.5 text-xs font-medium text-contrast flex items-center gap-2.5">
					<RefreshCwIcon class="size-4 animate-spin text-brand shrink-0" aria-hidden="true" />
					<span>{{ m.blockedWatchActive }}</span>
				</div>
				<div class="flex flex-wrap items-center gap-2">
					<Button size="sm" type="colored" color="brand" @click="openAllBlockedInBrowser">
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
				<div class="flex flex-col gap-2 max-h-[280px] overflow-y-auto">
					<div
						v-for="item in blockedFiles"
						:key="item.fileId"
						class="rounded-xl border border-solid border-surface-4 bg-surface-2 px-3 py-2 flex items-center justify-between gap-3"
					>
						<span class="text-sm text-contrast truncate">{{ item.fileName }}</span>
						<Button size="sm" type="outlined" @click="openExternalPage(item.downloadPageUrl)">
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
	</div>
</template>

<script setup lang="ts">
import {
	CurseForgeIcon,
	DownloadIcon,
	ExternalIcon,
	HistoryIcon,
	LinkIcon,
	RefreshCwIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Avatar,
	Button,
	LoadingIndicator,
	NewModal,
	injectNotificationManager,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, onBeforeUnmount, ref } from 'vue'

import {
	type CfBlockedFile,
	type CfFile,
	type CfInstallProgressEvent,
	cfCheckModpackUpdate,
	cfClaimBlockedFromDownloads,
	cfGetInstanceLink,
	cfGetModFiles,
	cfUpdateModpack,
} from '@/helpers/curseforge'
import { toError } from '@/helpers/errors'
import type { GameInstance } from '@/helpers/types'
import i18n from '@/i18n.config'
import { instanceKeys } from '@/features/instances/queries'

const props = defineProps<{
	instance: GameInstance
	offline: boolean
}>()

const emit = defineEmits<{
	updated: []
	openLinkModal: []
}>()

const queryClient = useQueryClient()
const { addNotification, handleError } = injectNotificationManager()

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

const messagesRu = {
	updatingTitle: 'Обновление сборки CurseForge',
	updateAvailableBadge: 'Доступно обновление',
	updateNowBtn: 'Обновить',
	versionsBtn: 'Версии',
	checkBtn: 'Проверить',
	checkUpdatesTooltip: 'Проверить обновления на CurseForge',
	openOnCfTooltip: 'Открыть страницу сборки на CurseForge',
	linkSettingsTooltip: 'Изменить привязку CurseForge',
	checkingStatus: 'Проверяем обновления...',
	checkFailedStatus: 'Не удалось проверить обновления',
	upToDateStatus: 'Актуальная версия',
	versionsModalHeader: 'версии сборки',
	versionsModalDesc:
		'Выберите любую версию для обновления, отката или переустановки. Сохранения миров, servers.dat, options.txt и сторонние моды сохраняются.',
	noVersionsFound: 'Доступные версии не найдены.',
	installedBadge: 'Установлена',
	reinstallBtn: 'Переустановить',
	installVersionBtn: 'Установить',
	closeBtn: 'Закрыть',
	blockedTitle: 'Требуется ручная загрузка файлов',
	blockedHeader: 'Некоторые моды запретили прямое скачивание через API',
	blockedWatchActive:
		'Отслеживание папки Загрузки активно: скачайте файлы в браузере, они автоматически перенесутся в сборку.',
	blockedOpenAllBtn: 'Открыть все в браузере и ждать загрузки',
	blockedScanNowBtn: 'Проверить Загрузки сейчас',
	downloadBtn: 'Скачать',
	updateSuccessTitle: 'Сборка обновлена',
	claimedTitle: 'Файлы добавлены в сборку',
	stages: {
		downloading_pack: 'Загрузка архива сборки...',
		updating_loader: 'Обновление версии Minecraft и загрузчика...',
		resolving_files: 'Получение списка файлов сборки...',
		downloading_mods: 'Загрузка новых и обновленных модов...',
		extracting_overrides: 'Обновление конфигов (с сохранением настроек и миров)...',
		finalizing: 'Синхронизация файлов сборки...',
		succeeded: 'Обновление завершено',
		failed: 'Ошибка обновления',
	} as Record<string, string>,
}

const messagesEn = {
	updatingTitle: 'Updating CurseForge Modpack',
	updateAvailableBadge: 'Update available',
	updateNowBtn: 'Update',
	versionsBtn: 'Versions',
	checkBtn: 'Check',
	checkUpdatesTooltip: 'Check CurseForge for updates',
	openOnCfTooltip: 'Open modpack page on CurseForge',
	linkSettingsTooltip: 'Configure CurseForge link',
	checkingStatus: 'Checking for updates...',
	checkFailedStatus: 'Update check failed',
	upToDateStatus: 'Up to date',
	versionsModalHeader: 'modpack versions',
	versionsModalDesc:
		'Pick any version to update, downgrade, or reinstall. Worlds, servers.dat, options.txt, and user-added mods are preserved.',
	noVersionsFound: 'No versions found.',
	installedBadge: 'Installed',
	reinstallBtn: 'Reinstall',
	installVersionBtn: 'Install',
	closeBtn: 'Close',
	blockedTitle: 'Manual Browser Download Required',
	blockedHeader: 'Some mods restrict direct API downloads',
	blockedWatchActive:
		'Watching your Downloads folder: download the files in your browser and they will be imported automatically.',
	blockedOpenAllBtn: 'Open all in browser and watch Downloads',
	blockedScanNowBtn: 'Scan Downloads now',
	downloadBtn: 'Download',
	updateSuccessTitle: 'Modpack updated',
	claimedTitle: 'Files imported into modpack',
	stages: {
		downloading_pack: 'Downloading modpack archive...',
		updating_loader: 'Updating Minecraft and mod loader...',
		resolving_files: 'Resolving modpack manifest files...',
		downloading_mods: 'Downloading new and updated mods...',
		extracting_overrides: 'Extracting overrides (preserving user settings and worlds)...',
		finalizing: 'Syncing instance content...',
		succeeded: 'Update complete',
		failed: 'Update failed',
	} as Record<string, string>,
}

const m = computed(() => (isRu.value ? messagesRu : messagesEn))

const linkQuery = useQuery({
	queryKey: computed(() => ['cf-instance-link', props.instance.id]),
	queryFn: () => cfGetInstanceLink(props.instance.id),
	enabled: computed(() => !!props.instance.id),
	networkMode: 'always',
})

const link = computed(() => linkQuery.data.value ?? null)

const updateQuery = useQuery({
	queryKey: computed(() => [
		'cf-modpack-update',
		props.instance.id,
		link.value?.modId ?? 0,
		link.value?.fileId ?? 0,
	]),
	queryFn: () => cfCheckModpackUpdate(props.instance.id),
	enabled: computed(
		() =>
			!!link.value &&
			!props.offline &&
			props.instance.install_stage === 'installed',
	),
	staleTime: 10 * 60_000,
	retry: false,
})

const updateInfo = computed(() => updateQuery.data.value ?? null)
const updateErrorText = computed(() =>
	updateQuery.error.value ? toError(updateQuery.error.value).message : '',
)

const updating = ref(false)
const progressEvent = ref<CfInstallProgressEvent | null>(null)
const isBusy = computed(
	() =>
		updating.value ||
		props.instance.content_locked ||
		props.instance.install_stage !== 'installed',
)

const progressStageLabel = computed(() => {
	const stage = progressEvent.value?.stage ?? 'downloading_pack'
	return m.value.stages[stage] ?? stage
})

const versionsModalRef = ref<InstanceType<typeof NewModal> | null>(null)
const loadingModalFiles = ref(false)
const modalFiles = ref<CfFile[]>([])

const blockedModalRef = ref<InstanceType<typeof NewModal> | null>(null)
const blockedFiles = ref<CfBlockedFile[]>([])
const blockedTargetInstanceId = ref(props.instance.id)
const blockedSummary = ref('')
const claimingDownloads = ref(false)
let downloadsWatcherTimer: ReturnType<typeof setInterval> | null = null
let downloadsWatcherInFlight = false
let blockedOpenTimers: ReturnType<typeof setTimeout>[] = []
let isUnmounted = false
let activeUnlisten: UnlistenFn | null = null

function clearBlockedOpenTimers() {
	for (const timer of blockedOpenTimers) {
		clearTimeout(timer)
	}
	blockedOpenTimers = []
}

function stopDownloadsWatcher() {
	clearBlockedOpenTimers()
	if (downloadsWatcherTimer) {
		clearInterval(downloadsWatcherTimer)
		downloadsWatcherTimer = null
	}
	downloadsWatcherInFlight = false
}

async function scanDownloadsForBlocked(silent: boolean) {
	if (isUnmounted || downloadsWatcherInFlight || blockedFiles.value.length === 0) return
	const targetInstanceId = blockedTargetInstanceId.value
	downloadsWatcherInFlight = true
	if (!silent) claimingDownloads.value = true
	try {
		const res = await cfClaimBlockedFromDownloads(targetInstanceId, blockedFiles.value)
		if (res.claimedFileIds.length > 0) {
			await queryClient.invalidateQueries({
				queryKey: instanceKeys.content(targetInstanceId),
			})
			if (isUnmounted) return
			const claimedSet = new Set(res.claimedFileIds)
			blockedFiles.value = blockedFiles.value.filter((f) => !claimedSet.has(f.fileId))
			addNotification({
				title: m.value.claimedTitle,
				text: res.claimedFileNames.join(', '),
				type: 'success',
			})
			if (blockedFiles.value.length === 0) {
				stopDownloadsWatcher()
				blockedModalRef.value?.hide()
				emit('updated')
			}
		}
	} catch (error) {
		if (!silent && !isUnmounted) handleError(toError(error))
	} finally {
		downloadsWatcherInFlight = false
		if (!silent && !isUnmounted) claimingDownloads.value = false
	}
}

function checkDownloadsNow() {
	void scanDownloadsForBlocked(false)
}

function openBlockedModal(files: CfBlockedFile[], summary: string, targetInstanceId: string) {
	if (isUnmounted) return
	blockedTargetInstanceId.value = targetInstanceId
	blockedFiles.value = files
	blockedSummary.value = summary
	stopDownloadsWatcher()
	blockedModalRef.value?.show()
	downloadsWatcherTimer = setInterval(() => {
		void scanDownloadsForBlocked(true)
	}, 2500)
}

function openAllBlockedInBrowser() {
	clearBlockedOpenTimers()
	blockedFiles.value.forEach((item, idx) => {
		const timer = setTimeout(() => {
			if (!isUnmounted) {
				openExternalPage(item.downloadPageUrl)
			}
		}, idx * 250)
		blockedOpenTimers.push(timer)
	})
}

function openExternalPage(url?: string | null) {
	if (!url) return
	void openUrl(url)
}

async function openVersionsModal() {
	if (!link.value) return
	versionsModalRef.value?.show()
	if (updateInfo.value && updateInfo.value.availableFiles.length > 0) {
		modalFiles.value = updateInfo.value.availableFiles
		return
	}
	loadingModalFiles.value = true
	try {
		const resp = await cfGetModFiles({ modId: link.value.modId, pageSize: 50 })
		modalFiles.value = [...resp.data].sort(
			(a, b) => Date.parse(b.fileDate) - Date.parse(a.fileDate) || b.id - a.id,
		)
	} catch (error) {
		handleError(toError(error))
	} finally {
		loadingModalFiles.value = false
	}
}

function selectVersionAndUpdate(fileId: number) {
	versionsModalRef.value?.hide()
	void startUpdate(fileId)
}

async function startUpdate(targetFileId: number) {
	if (props.offline || isBusy.value || !link.value) return
	const targetInstanceId = props.instance.id
	updating.value = true
	progressEvent.value = null

	let unlisten: UnlistenFn | null = null
	try {
		unlisten = await listen<CfInstallProgressEvent>(
			'curseforge-install-progress',
			(event) => {
				if (event.payload.instanceId === targetInstanceId) {
					progressEvent.value = event.payload
				}
			},
		)
		if (isUnmounted) {
			unlisten()
			unlisten = null
			return
		}
		activeUnlisten = unlisten

		const res = await cfUpdateModpack(targetInstanceId, targetFileId)
		await Promise.all([
			queryClient.invalidateQueries({ queryKey: ['cf-instance-link', targetInstanceId] }),
			queryClient.invalidateQueries({ queryKey: ['cf-modpack-update', targetInstanceId] }),
			queryClient.invalidateQueries({ queryKey: instanceKeys.detail(targetInstanceId) }),
			queryClient.invalidateQueries({ queryKey: instanceKeys.content(targetInstanceId) }),
			queryClient.invalidateQueries({ queryKey: instanceKeys.list() }),
		])
		if (isUnmounted) return
		emit('updated')

		if (res.blockedFiles.length > 0) {
			const summary = isRu.value
				? `Сборка «${res.instanceName}» обновлена до «${res.link.fileDisplayName || res.link.fileName}» (установлено: ${res.installedFiles}, сохранено без перезагрузки: ${res.skippedFiles}, удалено устаревших: ${res.removedFiles}), но ${res.blockedFiles.length} файл(ов) требуют загрузки через браузер:`
				: `Updated "${res.instanceName}" to "${res.link.fileDisplayName || res.link.fileName}" (${res.installedFiles} installed, ${res.skippedFiles} kept, ${res.removedFiles} removed), but ${res.blockedFiles.length} file(s) require browser download:`
			openBlockedModal(res.blockedFiles, summary, targetInstanceId)
		} else {
			addNotification({
				title: m.value.updateSuccessTitle,
				text: isRu.value
					? `${res.link.modName}: ${res.link.fileDisplayName || res.link.fileName} (установлено: ${res.installedFiles}, без изменений: ${res.skippedFiles}, удалено: ${res.removedFiles}).`
					: `${res.link.modName}: ${res.link.fileDisplayName || res.link.fileName} (${res.installedFiles} installed, ${res.skippedFiles} unchanged, ${res.removedFiles} removed).`,
				type: 'success',
			})
		}
	} catch (error) {
		if (!isUnmounted) handleError(toError(error))
	} finally {
		if (unlisten) {
			unlisten()
			if (activeUnlisten === unlisten) {
				activeUnlisten = null
			}
		}
		if (!isUnmounted) {
			updating.value = false
		}
	}
}

function releaseTypeLabel(releaseType: number): string {
	if (releaseType === 1) return 'Release'
	if (releaseType === 2) return 'Beta'
	return 'Alpha'
}

function releaseTypeClass(releaseType: number): string {
	if (releaseType === 1) return 'bg-highlight-green text-green'
	if (releaseType === 2) return 'bg-highlight-blue text-blue'
	return 'bg-highlight-orange text-orange'
}

function formatDate(iso: string): string {
	const ts = Date.parse(iso)
	if (Number.isNaN(ts)) return iso
	return new Date(ts).toLocaleDateString(isRu.value ? 'ru-RU' : 'en-US')
}

onBeforeUnmount(() => {
	isUnmounted = true
	stopDownloadsWatcher()
	if (activeUnlisten) {
		activeUnlisten()
		activeUnlisten = null
	}
})
</script>
