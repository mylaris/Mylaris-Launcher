<script setup lang="ts">
import {
	CheckIcon,
	DownloadIcon,
	RefreshCwIcon,
	RotateCounterClockwiseIcon,
	UpdatedIcon,
} from '@modrinth/assets'
import { Admonition, Button, Toggle, injectNotificationManager } from '@modrinth/ui'
import { computed, onMounted, onUnmounted, ref } from 'vue'

import i18n from '@/i18n.config'
import {
	applyPendingModrinthUpdate,
	getModrinthUpdateSyncStatus,
	type ModrinthSyncStatus,
	setModrinthAutoSync,
	startModrinthUpdateSync,
} from '@/platform/app-lib/settings/commands'

const { addNotification, handleError } = injectNotificationManager()

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

const status = ref<ModrinthSyncStatus | null>(null)
const checking = ref(false)
const startingSync = ref(false)
const togglingAuto = ref(false)
const applyingRestart = ref(false)

let pollTimer: ReturnType<typeof setInterval> | null = null

const t = computed(() =>
	isRu.value
		? {
				title: 'Синхронизация обновлений с Modrinth App',
				description:
					'Автоматически отслеживает обновления оригинального Modrinth App, подтягивает изменения в ветку mylaris и пересобирает Mylaris Launcher без потери ваших функций и тем.',
				checkNow: 'Проверить обновления',
				baseLabel: 'База Mylaris',
				installedLabel: 'Modrinth App на ПК',
				onlineLabel: 'Последний релиз',
				notInstalled: 'Не найден на ПК',
				unknown: 'Неизвестно',
				autoSyncTitle: 'Автоматическая синхронизация при обновлении Modrinth App',
				autoSyncDesc:
					'Проверяет обновления при запуске и в фоне через задачу Windows (MylarisModrinthUpdateSync), автоматически собирает новую версию и предлагает перезапуск.',
				taskActive: 'Фоновая задача Windows активна',
				taskInactive: 'Фоновая задача Windows отключена',
				syncBtnUpdate: 'Обновить до',
				syncBtnRebuild: 'Синхронизировать и пересобрать',
				restartApplyBtn: 'Перезапустить и применить',
				conflictHeader: 'Обнаружены конфликты слияния с upstream',
				errorHeader: 'Ошибка синхронизации обновлений',
				readyHeader: 'Новая версия Mylaris Launcher готова к запуску',
				statuses: {
					up_to_date: 'Актуально',
					update_available: 'Доступно обновление',
					syncing: 'Синхронизация и сборка...',
					ready_to_restart: 'Готово к перезапуску',
					conflict: 'Требуется проверка конфликта',
					error: 'Ошибка',
				} as Record<string, string>,
				toastStarted: 'Синхронизация обновлений запущена в фоне',
				toastAutoOn: 'Автосинхронизация и задача Windows включены',
				toastAutoOff: 'Автосинхронизация отключена',
			}
		: {
				title: 'Modrinth App Update Synchronization',
				description:
					'Tracks updates to official Modrinth App, merges upstream improvements onto branch mylaris, and rebuilds Mylaris Launcher while preserving all custom features and themes.',
				checkNow: 'Check for updates',
				baseLabel: 'Mylaris base',
				installedLabel: 'Installed Modrinth App',
				onlineLabel: 'Latest release',
				notInstalled: 'Not installed locally',
				unknown: 'Unknown',
				autoSyncTitle: 'Automatically sync when Modrinth App updates',
				autoSyncDesc:
					'Checks updates at startup and in the background via Windows Task Scheduler (MylarisModrinthUpdateSync), rebuilds automatically, and prompts to restart.',
				taskActive: 'Windows background task active',
				taskInactive: 'Windows background task disabled',
				syncBtnUpdate: 'Update to',
				syncBtnRebuild: 'Sync & rebuild now',
				restartApplyBtn: 'Restart & apply update',
				conflictHeader: 'Upstream merge conflicts detected',
				errorHeader: 'Update sync failed',
				readyHeader: 'Updated Mylaris Launcher is ready',
				statuses: {
					up_to_date: 'Up to date',
					update_available: 'Update available',
					syncing: 'Syncing & building...',
					ready_to_restart: 'Ready to restart',
					conflict: 'Conflict needs review',
					error: 'Error',
				} as Record<string, string>,
				toastStarted: 'Background update sync started',
				toastAutoOn: 'Auto-sync and Windows background task enabled',
				toastAutoOff: 'Auto-sync disabled',
			},
)

const statusLabel = computed(() => {
	const code = status.value?.status ?? 'up_to_date'
	return t.value.statuses[code] ?? code
})

const statusBadgeClass = computed(() => {
	switch (status.value?.status) {
		case 'ready_to_restart':
		case 'up_to_date':
			return 'bg-[--color-green-highlight] text-[--color-green]'
		case 'update_available':
		case 'syncing':
			return 'bg-brand-highlight text-brand'
		case 'conflict':
		case 'error':
			return 'bg-[--color-red-highlight] text-[--color-red]'
		default:
			return 'bg-button-bg text-secondary'
	}
})

function syncPollTimer() {
	const shouldPoll = status.value?.status === 'syncing'
	if (shouldPoll && pollTimer === null) {
		pollTimer = setInterval(() => {
			void refreshStatus(false)
		}, 4000)
	} else if (!shouldPoll && pollTimer !== null) {
		clearInterval(pollTimer)
		pollTimer = null
	}
}

async function refreshStatus(checkOnline = true) {
	if (checking.value) return
	checking.value = true
	try {
		status.value = await getModrinthUpdateSyncStatus(checkOnline)
		syncPollTimer()
	} catch (error) {
		handleError(error)
	} finally {
		checking.value = false
	}
}

async function handleStartSync(force = false) {
	if (startingSync.value) return
	startingSync.value = true
	try {
		status.value = await startModrinthUpdateSync(force)
		syncPollTimer()
		addNotification({
			title: t.value.title,
			text: t.value.toastStarted,
			type: 'info',
		})
	} catch (error) {
		handleError(error)
	} finally {
		startingSync.value = false
	}
}

async function handleToggleAutoSync(nextVal: boolean) {
	if (togglingAuto.value) return
	togglingAuto.value = true
	try {
		status.value = await setModrinthAutoSync(nextVal)
		addNotification({
			title: t.value.title,
			text: nextVal ? t.value.toastAutoOn : t.value.toastAutoOff,
			type: 'success',
		})
	} catch (error) {
		handleError(error)
	} finally {
		togglingAuto.value = false
	}
}

async function handleApplyAndRestart() {
	if (applyingRestart.value) return
	applyingRestart.value = true
	try {
		await applyPendingModrinthUpdate()
	} catch (error) {
		applyingRestart.value = false
		handleError(error)
	}
}

onMounted(() => {
	void refreshStatus(true)
})

onUnmounted(() => {
	if (pollTimer !== null) {
		clearInterval(pollTimer)
		pollTimer = null
	}
})
</script>

<template>
	<div class="flex flex-col gap-3 rounded-2xl border border-solid border-surface-4 bg-bg-raised p-4">
		<div class="flex flex-wrap items-start justify-between gap-3">
			<div class="flex items-start gap-2.5 min-w-0">
				<UpdatedIcon class="size-5 text-brand mt-0.5 shrink-0" aria-hidden="true" />
				<div class="min-w-0">
					<div class="flex flex-wrap items-center gap-2">
						<h2 class="m-0 text-lg font-semibold text-contrast">{{ t.title }}</h2>
						<span
							v-if="status"
							class="rounded-full px-2.5 py-0.5 text-xs font-semibold"
							:class="statusBadgeClass"
						>
							{{ statusLabel }}
						</span>
					</div>
					<p class="mt-1 mb-0 text-sm text-secondary leading-snug">
						{{ t.description }}
					</p>
				</div>
			</div>
			<Button
				size="sm"
				type="outlined"
				:loading="checking"
				@click="refreshStatus(true)"
			>
				<RefreshCwIcon class="size-4" aria-hidden="true" />
				{{ t.checkNow }}
			</Button>
		</div>

		<div v-if="status" class="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
			<div class="rounded-xl bg-surface-2 px-3 py-2 border border-solid border-surface-4">
				<div class="text-xs text-secondary">{{ t.baseLabel }}</div>
				<div class="text-sm font-semibold text-contrast truncate mt-0.5">
					{{
						status.syncedModrinthVersion
							? `v${status.syncedModrinthVersion}`
							: t.unknown
					}}
					<span v-if="status.syncedUpstreamCommit" class="text-xs font-normal text-secondary">
						({{ status.syncedUpstreamCommit }})
					</span>
				</div>
			</div>
			<div class="rounded-xl bg-surface-2 px-3 py-2 border border-solid border-surface-4">
				<div class="text-xs text-secondary">{{ t.installedLabel }}</div>
				<div class="text-sm font-semibold text-contrast truncate mt-0.5">
					{{
						status.installedModrinthVersion
							? `v${status.installedModrinthVersion}`
							: t.notInstalled
					}}
				</div>
			</div>
			<div class="rounded-xl bg-surface-2 px-3 py-2 border border-solid border-surface-4">
				<div class="text-xs text-secondary">{{ t.onlineLabel }}</div>
				<div class="text-sm font-semibold text-contrast truncate mt-0.5">
					{{
						status.onlineModrinthVersion
							? `v${status.onlineModrinthVersion}`
							: t.unknown
					}}
				</div>
			</div>
		</div>

		<div
			v-if="status"
			class="flex flex-wrap items-center justify-between gap-3 rounded-xl bg-surface-2 px-3.5 py-2.5 border border-solid border-surface-4"
		>
			<div class="min-w-0 flex-1">
				<div class="text-sm font-medium text-contrast">{{ t.autoSyncTitle }}</div>
				<div class="text-xs text-secondary mt-0.5">{{ t.autoSyncDesc }}</div>
				<div class="text-xs text-secondary mt-1">
					{{ status.backgroundTaskInstalled ? t.taskActive : t.taskInactive }}
				</div>
			</div>
			<Toggle
				:model-value="status.autoSyncEnabled"
				:disabled="togglingAuto"
				@update:model-value="handleToggleAutoSync"
			/>
		</div>

		<Admonition
			v-if="status?.status === 'conflict'"
			type="warning"
			:header="t.conflictHeader"
		>
			<p class="m-0 text-sm">{{ status.message }}</p>
			<ul v-if="status.conflictFiles.length > 0" class="mt-2 mb-0 pl-5 text-xs">
				<li v-for="file in status.conflictFiles" :key="file">{{ file }}</li>
			</ul>
		</Admonition>

		<Admonition
			v-else-if="status?.status === 'error'"
			type="critical"
			:header="t.errorHeader"
		>
			{{ status.message }}
		</Admonition>

		<Admonition
			v-else-if="status?.pendingBinaryReady"
			type="info"
			:header="t.readyHeader"
		>
			{{ status.message }}
		</Admonition>

		<div
			v-else-if="status?.message"
			class="text-xs text-secondary flex items-center gap-2"
		>
			<CheckIcon v-if="status.status === 'up_to_date'" class="size-3.5 text-[--color-green] shrink-0" />
			<span>{{ status.message }}</span>
		</div>

		<div v-if="status" class="flex flex-wrap items-center gap-2">
			<Button
				v-if="status.pendingBinaryReady"
				size="sm"
				type="colored"
				color="brand"
				:loading="applyingRestart"
				@click="handleApplyAndRestart"
			>
				<RotateCounterClockwiseIcon class="size-4" aria-hidden="true" />
				{{ t.restartApplyBtn }}
			</Button>

			<Button
				size="sm"
				:type="status.updateAvailable && !status.pendingBinaryReady ? 'colored' : 'outlined'"
				:color="status.updateAvailable && !status.pendingBinaryReady ? 'brand' : undefined"
				:loading="startingSync || status.status === 'syncing'"
				:disabled="startingSync || status.status === 'syncing'"
				@click="handleStartSync(!status.updateAvailable)"
			>
				<DownloadIcon class="size-4" aria-hidden="true" />
				{{
					status.updateAvailable && status.latestModrinthVersion
						? `${t.syncBtnUpdate} v${status.latestModrinthVersion}`
						: t.syncBtnRebuild
				}}
			</Button>
		</div>
	</div>
</template>
