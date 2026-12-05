<script setup lang="ts">
import {
	CheckIcon,
	FolderSearchIcon,
	LinkIcon,
	RefreshCwIcon,
	UnlinkIcon,
	UserIcon,
} from '@modrinth/assets'
import { Admonition, Button, Checkbox, injectNotificationManager } from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, onMounted, ref } from 'vue'

import { injectMinecraftAccounts } from '@/features/minecraft-accounts/context'
import { appSettingsKeys } from '@/helpers/settings'
import { restartApp } from '@/helpers/utils.js'
import i18n from '@/i18n.config'
import { instanceKeys } from '@/pages/instance/query-options'
import {
	detectOriginalLauncher,
	getOriginalInstanceSyncStatus,
	linkOriginalLauncher,
	type OriginalInstanceSyncStatus,
	type OriginalLauncherInfo,
	setOriginalInstanceSyncOptions,
	syncOriginalLauncherInstances,
	unlinkOriginalLauncher,
} from '@/platform/app-lib/settings/commands'
import { pickDirectory } from '@/platform/dialogs'

const { addNotification, handleError } = injectNotificationManager()
const queryClient = useQueryClient()

let minecraftAccounts: ReturnType<typeof injectMinecraftAccounts> | null = null
try {
	minecraftAccounts = injectMinecraftAccounts()
} catch {
	minecraftAccounts = null
}

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

const info = ref<OriginalLauncherInfo | null>(null)
const syncStatus = ref<OriginalInstanceSyncStatus | null>(null)
const customPath = ref<string | null>(null)
const loading = ref(false)
const syncing = ref(false)
const savingOptions = ref(false)
const linkInstances = ref(true)
const importAccounts = ref(true)
const autoSyncEnabled = ref(true)
const mirrorDeletions = ref(true)
const pendingRestart = ref(false)

const t = computed(() =>
	isRu.value
		? {
				title: 'Оригинальный Modrinth App',
				description:
					'Подключите папку оригинального Modrinth App без копирования файлов, чтобы запускать все ваши сборки, автоматически получать новые и обновленные сборки из оригинала и перенести аккаунты со скинами.',
				notDetected:
					'Папка оригинального Modrinth App не найдена автоматически. Выберите папку вручную, если она расположена в другом месте.',
				chooseFolder: 'Выбрать папку',
				refresh: 'Обновить',
				statusLinked: 'Подключено',
				statusNotLinked: 'Не подключено',
				instancesLabel: 'Сборки',
				accountsLabel: 'Аккаунты Minecraft',
				skinsLabel: 'Скины',
				javaLabel: 'Версии Java',
				modrinthAccountsLabel: 'Аккаунты Modrinth',
				noAccountsFound: 'нет сохраненных аккаунтов',
				lockedWarning:
					'Оригинальный Modrinth App сейчас запущен. Живая синхронизация сборок и импорт аккаунтов работают даже во время его работы, но при первом переключении папки рекомендуется сначала закрыть оригинальный лаунчер.',
				noDbWarning:
					'В выбранной папке нет файла базы данных app.db. Укажите корневую папку данных ModrinthApp (например, AppData\\Roaming\\ModrinthApp).',
				linkInstancesOption: 'Использовать сборки из этой папки без копирования файлов',
				importAccountsOption: 'Импортировать аккаунты Minecraft, токены, Modrinth-сессии и скины',
				autoSyncOption: 'Автоматически синхронизировать сборки при запуске и в фоне',
				mirrorDeletionsOption:
					'Удалять в Mylaris сборки, удаленные в оригинальном Modrinth App (не затрагивает сборки Mylaris и CurseForge)',
				connectButton: 'Подключить и синхронизировать',
				resyncButton: 'Синхронизировать сейчас',
				unlinkButton: 'Отключить папку',
				restartRequiredTitle: 'Для применения папки сборок нужен перезапуск',
				restartRequiredBody:
					'Настройки пути обновлены без перемещения файлов оригинального лаунчера. Перезапустите Mylaris Launcher, чтобы открыть список сборок.',
				restartNow: 'Перезапустить сейчас',
				syncDoneTitle: 'Синхронизация завершена',
				syncUpToDateText: 'Все сборки уже синхронизированы.',
				syncOptionsUpdatedTitle: 'Настройки синхронизации обновлены',
				syncStatusHeader: 'Живая синхронизация сборок',
				trackedLabel: 'Отслеживается сборок',
				lastSyncLabel: 'Последняя синхронизация',
				lastDiffLabel: 'Последний обмен',
				neverSynced: 'еще не выполнялась',
				unlinkDoneTitle: 'Папка отключена',
				unlinkDoneText:
					'Mylaris Launcher вернется к своей стандартной папке после перезапуска. Файлы Modrinth App остались нетронутыми.',
			}
		: {
				title: 'Original Modrinth App',
				description:
					'Link your original Modrinth App directory without copying files to run existing instances, automatically sync new or updated instances, and import accounts and skins.',
				notDetected:
					'Original Modrinth App directory was not detected automatically. Choose its folder manually if stored elsewhere.',
				chooseFolder: 'Choose folder',
				refresh: 'Refresh',
				statusLinked: 'Linked',
				statusNotLinked: 'Not linked',
				instancesLabel: 'Instances',
				accountsLabel: 'Minecraft accounts',
				skinsLabel: 'Skins',
				javaLabel: 'Java versions',
				modrinthAccountsLabel: 'Modrinth accounts',
				noAccountsFound: 'none saved',
				lockedWarning:
					'Original Modrinth App is currently running. Live instance sync and account import work side-by-side, though closing it once before the very first folder switch is recommended.',
				noDbWarning:
					'Selected folder does not contain an app.db database. Choose the root ModrinthApp data folder (e.g. AppData\\Roaming\\ModrinthApp).',
				linkInstancesOption: 'Use instances from this folder directly without copying files',
				importAccountsOption: 'Import Minecraft accounts, Modrinth sessions, and skins',
				autoSyncOption: 'Automatically sync instances on startup and in the background',
				mirrorDeletionsOption:
					'Remove instances deleted in original Modrinth App (keeps Mylaris and CurseForge instances)',
				connectButton: 'Connect & Sync',
				resyncButton: 'Sync now',
				unlinkButton: 'Unlink folder',
				restartRequiredTitle: 'Restart required to load linked instances',
				restartRequiredBody:
					'Directory settings were updated without moving or modifying original Modrinth App files. Restart Mylaris Launcher to load the instances.',
				restartNow: 'Restart now',
				syncDoneTitle: 'Sync complete',
				syncUpToDateText: 'All instances are already up to date.',
				syncOptionsUpdatedTitle: 'Sync settings updated',
				syncStatusHeader: 'Live instance sync',
				trackedLabel: 'Tracked instances',
				lastSyncLabel: 'Last sync',
				lastDiffLabel: 'Last changes',
				neverSynced: 'not yet run',
				unlinkDoneTitle: 'Folder unlinked',
				unlinkDoneText:
					'Mylaris Launcher will use its own default directory after restart. Modrinth App files were left untouched.',
			},
)

const previewInstancesText = computed(() => {
	const names = info.value?.instance_names_preview ?? []
	if (names.length === 0) return ''
	const shown = names.slice(0, 4).join(', ')
	const remaining = Math.max(0, (info.value?.instances_count ?? 0) - 4)
	return remaining > 0 ? `${shown} +${remaining}` : shown
})

const canSync = computed(
	() =>
		Boolean(info.value?.exists && info.value?.has_db) &&
		(info.value?.is_currently_linked || linkInstances.value || importAccounts.value) &&
		!syncing.value &&
		!loading.value,
)

const formattedLastSync = computed(() => {
	const raw = syncStatus.value?.last_sync_at
	if (!raw) return t.value.neverSynced
	const d = new Date(raw)
	return Number.isNaN(d.getTime()) ? raw : d.toLocaleString()
})

const formattedLastDiff = computed(() => {
	if (!syncStatus.value) return ''
	const added = syncStatus.value.last_added
	const updated = syncStatus.value.last_updated
	const removed = syncStatus.value.last_removed
	return isRu.value
		? `+${added} добавлено / ${updated} обновлено / -${removed} удалено`
		: `+${added} added / ${updated} updated / -${removed} removed`
})

async function refreshSyncStatus() {
	try {
		const status = await getOriginalInstanceSyncStatus()
		syncStatus.value = status
		autoSyncEnabled.value = status.auto_sync_enabled
		mirrorDeletions.value = status.mirror_deletions
	} catch {
		// Best-effort status fetch.
	}
}

async function refreshDetection(pathOverride?: string | null) {
	loading.value = true
	try {
		const target = pathOverride !== undefined ? pathOverride : customPath.value
		const [detected] = await Promise.all([
			detectOriginalLauncher(target),
			refreshSyncStatus(),
		])
		info.value = detected
		if (detected?.path) {
			customPath.value = detected.path
		}
	} catch (error) {
		handleError(error)
	} finally {
		loading.value = false
	}
}

async function chooseFolder() {
	try {
		const picked = await pickDirectory(t.value.chooseFolder)
		if (picked) {
			customPath.value = picked
			await refreshDetection(picked)
		}
	} catch (error) {
		handleError(error)
	}
}

async function updateSyncOptions(nextAuto: boolean, nextMirror: boolean) {
	if (savingOptions.value) return
	savingOptions.value = true
	autoSyncEnabled.value = nextAuto
	mirrorDeletions.value = nextMirror
	try {
		const status = await setOriginalInstanceSyncOptions(nextAuto, nextMirror)
		syncStatus.value = status
		autoSyncEnabled.value = status.auto_sync_enabled
		mirrorDeletions.value = status.mirror_deletions
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
	} catch (error) {
		handleError(error)
		await refreshSyncStatus()
	} finally {
		savingOptions.value = false
	}
}

async function runSync() {
	if (!info.value?.path || !canSync.value) return
	syncing.value = true
	try {
		const parts: string[] = []
		if (info.value.is_currently_linked) {
			const liveRes = await syncOriginalLauncherInstances(true)
			parts.push(
				isRu.value
					? `добавлено: ${liveRes.added}, обновлено: ${liveRes.updated}, удалено: ${liveRes.removed}`
					: `added: ${liveRes.added}, updated: ${liveRes.updated}, removed: ${liveRes.removed}`,
			)
			if (importAccounts.value) {
				const accRes = await linkOriginalLauncher(info.value.path, false, true)
				await minecraftAccounts?.value?.refreshValues()
				parts.push(
					isRu.value
						? `аккаунтов MC: ${accRes.minecraft_accounts_imported}, скинов: ${accRes.skins_imported}`
						: `MC accounts: ${accRes.minecraft_accounts_imported}, skins: ${accRes.skins_imported}`,
				)
			}
		} else {
			const res = await linkOriginalLauncher(
				info.value.path,
				linkInstances.value,
				importAccounts.value,
			)
			if (importAccounts.value) {
				await minecraftAccounts?.value?.refreshValues()
			}
			if (res.requires_restart) {
				pendingRestart.value = true
			}
			if (linkInstances.value) {
				parts.push(
					isRu.value
						? `сборок: ${res.instances_synced}`
						: `instances: ${res.instances_synced}`,
				)
			}
			if (importAccounts.value) {
				parts.push(
					isRu.value
						? `аккаунтов MC: ${res.minecraft_accounts_imported}, скинов: ${res.skins_imported}`
						: `MC accounts: ${res.minecraft_accounts_imported}, skins: ${res.skins_imported}`,
				)
			}
		}

		await Promise.all([
			queryClient.invalidateQueries({ queryKey: instanceKeys.all }),
			queryClient.invalidateQueries({ queryKey: appSettingsKeys.all }),
			queryClient.invalidateQueries({ queryKey: ['content-store'] }),
			refreshDetection(info.value.path),
		])

		addNotification({
			title: t.value.syncDoneTitle,
			text: parts.length > 0 ? parts.join(' | ') : t.value.syncUpToDateText,
			type: 'success',
		})
	} catch (error) {
		handleError(error)
	} finally {
		syncing.value = false
	}
}

async function runUnlink() {
	if (syncing.value || loading.value) return
	syncing.value = true
	try {
		await unlinkOriginalLauncher()
		await Promise.all([
			queryClient.invalidateQueries({ queryKey: appSettingsKeys.all }),
			refreshDetection(customPath.value),
		])
		pendingRestart.value = true
		addNotification({
			title: t.value.unlinkDoneTitle,
			text: t.value.unlinkDoneText,
			type: 'info',
		})
	} catch (error) {
		handleError(error)
	} finally {
		syncing.value = false
	}
}

function restartNow() {
	restartApp().catch(handleError)
}

onMounted(() => {
	void refreshDetection()
})
</script>

<template>
	<section class="flex flex-col gap-2.5" aria-labelledby="original-launcher-title">
		<div class="flex flex-col gap-1">
			<h2 id="original-launcher-title" class="m-0 text-lg font-semibold text-contrast">
				{{ t.title }}
			</h2>
			<p class="m-0 text-secondary">{{ t.description }}</p>
		</div>

		<div
			class="flex flex-col gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
		>
			<div v-if="info && info.exists" class="flex flex-col gap-3">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<span class="min-w-0 truncate text-sm font-semibold text-primary">
						{{ info.path }}
					</span>
					<span
						class="inline-flex shrink-0 items-center gap-1 rounded-full px-2.5 py-0.5 text-xs font-semibold"
						:class="
							info.is_currently_linked
								? 'bg-brand-highlight text-brand'
								: 'bg-surface-4 text-secondary'
						"
					>
						<CheckIcon v-if="info.is_currently_linked" class="size-3.5" aria-hidden="true" />
						{{ info.is_currently_linked ? t.statusLinked : t.statusNotLinked }}
					</span>
				</div>

				<Admonition v-if="!info.has_db" type="warning" :body="t.noDbWarning" />

				<div v-else class="grid grid-cols-1 gap-2 rounded-xl bg-surface-2 p-3 text-sm sm:grid-cols-2">
					<div class="flex flex-col gap-0.5">
						<span class="text-xs text-secondary">{{ t.instancesLabel }}</span>
						<span class="font-semibold text-contrast">{{ info.instances_count }}</span>
						<span v-if="previewInstancesText" class="truncate text-xs text-secondary">
							{{ previewInstancesText }}
						</span>
					</div>
					<div class="flex flex-col gap-0.5">
						<span class="text-xs text-secondary">{{ t.accountsLabel }}</span>
						<span class="flex items-center gap-1.5 font-semibold text-contrast">
							<UserIcon class="size-3.5 shrink-0 text-brand" aria-hidden="true" />
							<span class="truncate">
								{{
									info.minecraft_accounts.length > 0
										? info.minecraft_accounts.join(', ')
										: t.noAccountsFound
								}}
							</span>
						</span>
						<span class="text-xs text-secondary">
							{{ t.skinsLabel }}: {{ info.skins_count }} · {{ t.javaLabel }}:
							{{ info.java_versions_count }} · {{ t.modrinthAccountsLabel }}:
							{{ info.modrinth_accounts_count }}
						</span>
					</div>
				</div>

				<div
					v-if="info.is_currently_linked && syncStatus"
					class="flex flex-col gap-1 rounded-xl bg-surface-2 px-3 py-2 text-xs text-secondary"
				>
					<span class="font-semibold text-primary">{{ t.syncStatusHeader }}</span>
					<div class="flex flex-wrap gap-x-4 gap-y-1">
						<span>{{ t.trackedLabel }}: {{ syncStatus.tracked_instances_count }}</span>
						<span>{{ t.lastSyncLabel }}: {{ formattedLastSync }}</span>
						<span v-if="syncStatus.last_sync_at">
							{{ t.lastDiffLabel }}: {{ formattedLastDiff }}
						</span>
					</div>
				</div>

				<Admonition
					v-if="syncStatus?.last_error"
					type="warning"
					:body="syncStatus.last_error"
				/>

				<Admonition
					v-if="info.is_locked_by_other_process && !info.is_currently_linked"
					type="warning"
					:body="t.lockedWarning"
				/>

				<div v-if="info.has_db" class="flex flex-col gap-2">
					<Checkbox
						v-if="!info.is_currently_linked"
						v-model="linkInstances"
						:label="t.linkInstancesOption"
					/>
					<Checkbox v-model="importAccounts" :label="t.importAccountsOption" />
					<Checkbox
						:model-value="autoSyncEnabled"
						:disabled="savingOptions"
						:label="t.autoSyncOption"
						@update:model-value="(val: boolean) => updateSyncOptions(val, mirrorDeletions)"
					/>
					<Checkbox
						:model-value="mirrorDeletions"
						:disabled="savingOptions"
						:label="t.mirrorDeletionsOption"
						@update:model-value="(val: boolean) => updateSyncOptions(autoSyncEnabled, val)"
					/>
				</div>
			</div>

			<Admonition v-else type="info" :body="t.notDetected" />

			<Admonition
				v-if="pendingRestart"
				type="info"
				:header="t.restartRequiredTitle"
				:body="t.restartRequiredBody"
			>
				<template #actions>
					<Button type="colored" color="brand" @click="restartNow">
						<RefreshCwIcon aria-hidden="true" />
						{{ t.restartNow }}
					</Button>
				</template>
			</Admonition>

			<div class="flex flex-wrap gap-2">
				<Button v-if="info?.has_db" type="colored" color="brand" :disabled="!canSync" @click="runSync">
					<RefreshCwIcon v-if="info.is_currently_linked" :class="syncing ? 'animate-spin' : ''" aria-hidden="true" />
					<LinkIcon v-else aria-hidden="true" />
					{{ info.is_currently_linked ? t.resyncButton : t.connectButton }}
				</Button>
				<Button
					v-if="info?.is_currently_linked"
					type="outlined"
					:disabled="syncing || loading"
					@click="runUnlink"
				>
					<UnlinkIcon aria-hidden="true" />
					{{ t.unlinkButton }}
				</Button>
				<Button :disabled="syncing || loading" @click="chooseFolder">
					<FolderSearchIcon aria-hidden="true" />
					{{ t.chooseFolder }}
				</Button>
				<Button type="outlined" :disabled="syncing || loading" @click="refreshDetection()">
					<RefreshCwIcon aria-hidden="true" />
					{{ t.refresh }}
				</Button>
			</div>
		</div>
	</section>
</template>
