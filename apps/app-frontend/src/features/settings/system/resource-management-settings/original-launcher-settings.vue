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
import { pickDirectory } from '@/platform/dialogs'
import {
	detectOriginalLauncher,
	linkOriginalLauncher,
	type OriginalLauncherInfo,
	unlinkOriginalLauncher,
} from '@/platform/app-lib/settings/commands'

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
const customPath = ref<string | null>(null)
const loading = ref(false)
const syncing = ref(false)
const linkInstances = ref(true)
const importAccounts = ref(true)
const pendingRestart = ref(false)

const t = computed(() =>
	isRu.value
		? {
				title: 'Оригинальный Modrinth App',
				description:
					'Подключите папку оригинального Modrinth App без копирования файлов, чтобы запускать все ваши сборки и перенести аккаунты со скинами.',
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
					'Похоже, оригинальный Modrinth App сейчас запущен. Аккаунты можно импортировать сразу, но перед перезапуском с общей папкой сборок закройте оригинальный лаунчер.',
				noDbWarning:
					'В выбранной папке нет файла базы данных app.db. Укажите корневую папку данных ModrinthApp (например, AppData\\Roaming\\ModrinthApp).',
				linkInstancesOption: 'Использовать сборки из этой папки без копирования файлов',
				importAccountsOption: 'Импортировать аккаунты Minecraft, токены, Modrinth-сессии и скины',
				connectButton: 'Подключить и синхронизировать',
				resyncButton: 'Синхронизировать заново',
				unlinkButton: 'Отключить папку',
				restartRequiredTitle: 'Для применения папки сборок нужен перезапуск',
				restartRequiredBody:
					'Настройки пути обновлены без перемещения файлов оригинального лаунчера. Перезапустите Mylaris Launcher, чтобы открыть список сборок.',
				restartNow: 'Перезапустить сейчас',
				syncDoneTitle: 'Синхронизация завершена',
				unlinkDoneTitle: 'Папка отключена',
				unlinkDoneText:
					'Mylaris Launcher вернется к своей стандартной папке после перезапуска. Файлы Modrinth App остались нетронутыми.',
			}
		: {
				title: 'Original Modrinth App',
				description:
					'Link your original Modrinth App directory without copying files to use all existing instances and import accounts and skins.',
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
					'Original Modrinth App appears to be running right now. You can import accounts immediately, but close the original launcher before restarting with the shared instances folder.',
				noDbWarning:
					'Selected folder does not contain an app.db database. Choose the root ModrinthApp data folder (e.g. AppData\\Roaming\\ModrinthApp).',
				linkInstancesOption: 'Use instances from this folder directly without copying files',
				importAccountsOption: 'Import Minecraft accounts, Modrinth sessions, and skins',
				connectButton: 'Connect & Sync',
				resyncButton: 'Re-sync now',
				unlinkButton: 'Unlink folder',
				restartRequiredTitle: 'Restart required to load linked instances',
				restartRequiredBody:
					'Directory settings were updated without moving or modifying original Modrinth App files. Restart Mylaris Launcher to load the instances.',
				restartNow: 'Restart now',
				syncDoneTitle: 'Sync complete',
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
		(linkInstances.value || importAccounts.value) &&
		!syncing.value &&
		!loading.value,
)

async function refreshDetection(pathOverride?: string | null) {
	loading.value = true
	try {
		const target = pathOverride !== undefined ? pathOverride : customPath.value
		const detected = await detectOriginalLauncher(target)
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

async function runSync() {
	if (!info.value?.path || !canSync.value) return
	syncing.value = true
	try {
		const res = await linkOriginalLauncher(
			info.value.path,
			linkInstances.value,
			importAccounts.value,
		)
		if (importAccounts.value) {
			await minecraftAccounts?.value?.refreshValues()
		}
		await queryClient.invalidateQueries({ queryKey: appSettingsKeys.all })
		await queryClient.invalidateQueries({ queryKey: ['content-store'] })
		await refreshDetection(info.value.path)

		if (res.requires_restart) {
			pendingRestart.value = true
		}

		const parts: string[] = []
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

		addNotification({
			title: t.value.syncDoneTitle,
			text: parts.join(' | '),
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
		await queryClient.invalidateQueries({ queryKey: appSettingsKeys.all })
		await refreshDetection(customPath.value)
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

				<Admonition
					v-if="info.is_locked_by_other_process"
					type="warning"
					:body="t.lockedWarning"
				/>

				<div v-if="info.has_db" class="flex flex-col gap-2">
					<Checkbox v-model="linkInstances" :label="t.linkInstancesOption" />
					<Checkbox v-model="importAccounts" :label="t.importAccountsOption" />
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
					<LinkIcon aria-hidden="true" />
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
