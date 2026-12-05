<script setup lang="ts">
import { LinkIcon, PlusIcon, RefreshCwIcon, SearchIcon, SquarePlusIcon } from '@modrinth/assets'
import {
	Admonition,
	Button,
	defineMessages,
	injectNotificationManager,
	Input,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, inject, onMounted, ref } from 'vue'

import FilterMenu from '@/components/ui/library/library-toolbar/filter-menu.vue'
import NewGroupModal from '@/components/ui/library/library-toolbar/new-group-modal.vue'
import SortMenu from '@/components/ui/library/library-toolbar/sort-menu.vue'
import { useLibrary } from '@/components/ui/library/use-library'
import { restartApp } from '@/helpers/utils.js'
import i18n from '@/i18n.config'
import { instanceKeys } from '@/pages/instance/query-options'
import {
	detectOriginalLauncher,
	getOriginalInstanceSyncStatus,
	linkOriginalLauncher,
	type OriginalInstanceSyncStatus,
	type OriginalLauncherInfo,
	syncOriginalLauncherInstances,
} from '@/platform/app-lib/settings/commands'

const { search, selectedLibraryInstances, openNewGroupModal } = useLibrary()
const showCreationModal = inject<() => void>('showCreationModal')
const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const queryClient = useQueryClient()

const messages = defineMessages({
	search: { id: 'app.library.search.placeholder', defaultMessage: 'Search' },
	newGroup: { id: 'app.library.group.new', defaultMessage: 'New group' },
	newInstance: { id: 'app.library.instance.new', defaultMessage: 'New instance' },
})

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))
const originalInfo = ref<OriginalLauncherInfo | null>(null)
const originalSyncStatus = ref<OriginalInstanceSyncStatus | null>(null)
const syncingOriginal = ref(false)
const pendingRestart = ref(false)

const showSyncButton = computed(() =>
	Boolean(
		originalInfo.value?.exists &&
			originalInfo.value?.has_db &&
			(originalInfo.value.is_currently_linked || originalInfo.value.instances_count > 0),
	),
)

const syncButtonLabel = computed(() => {
	if (originalInfo.value?.is_currently_linked) {
		return isRu.value ? 'Синхр. Modrinth' : 'Sync Modrinth'
	}
	const count = originalInfo.value?.instances_count ?? 0
	return isRu.value ? `Синхр. из Modrinth (${count})` : `Sync from Modrinth (${count})`
})

const restartTexts = computed(() =>
	isRu.value
		? {
				title: 'Папка оригинального Modrinth App подключена',
				body: 'Перезапустите Mylaris Launcher, чтобы открыть сборки из оригинального лаунчера.',
				action: 'Перезапустить сейчас',
			}
		: {
				title: 'Original Modrinth App directory linked',
				body: 'Restart Mylaris Launcher to load instances from the original launcher.',
				action: 'Restart now',
			},
)

const selectedInstanceIds = computed(
	() =>
		new Set([...selectedLibraryInstances.value.values()].map((selection) => selection.instanceId)),
)

function openNewGroup() {
	openNewGroupModal(selectedInstanceIds.value)
}

async function refreshOriginalStatus() {
	try {
		const [info, status] = await Promise.all([
			detectOriginalLauncher(),
			getOriginalInstanceSyncStatus(),
		])
		originalInfo.value = info
		originalSyncStatus.value = status
	} catch {
		// Original launcher is optional; ignore detection failures in toolbar.
	}
}

async function handleSyncOriginal() {
	if (!originalInfo.value?.path || syncingOriginal.value) return
	syncingOriginal.value = true
	try {
		if (originalInfo.value.is_currently_linked) {
			const res = await syncOriginalLauncherInstances(true)
			await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
			await refreshOriginalStatus()
			const totalChanges = res.added + res.updated + res.removed
			addNotification({
				title: isRu.value ? 'Синхронизация завершена' : 'Sync complete',
				text:
					totalChanges > 0
						? isRu.value
							? `Добавлено: ${res.added}, обновлено: ${res.updated}, удалено: ${res.removed}`
							: `Added: ${res.added}, updated: ${res.updated}, removed: ${res.removed}`
						: isRu.value
							? 'Все сборки актуальны.'
							: 'All instances are up to date.',
				type: 'success',
			})
		} else {
			const res = await linkOriginalLauncher(originalInfo.value.path, true, true)
			await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
			await refreshOriginalStatus()
			if (res.requires_restart) {
				pendingRestart.value = true
			}
			addNotification({
				title: isRu.value ? 'Синхронизация завершена' : 'Sync complete',
				text: isRu.value
					? `Сборок: ${res.instances_synced}, аккаунтов MC: ${res.minecraft_accounts_imported}`
					: `Instances: ${res.instances_synced}, MC accounts: ${res.minecraft_accounts_imported}`,
				type: 'success',
			})
		}
	} catch (error) {
		handleError(error)
	} finally {
		syncingOriginal.value = false
	}
}

function restartNow() {
	restartApp().catch(handleError)
}

onMounted(() => {
	void refreshOriginalStatus()
})
</script>

<template>
	<div class="flex flex-col gap-2">
		<div class="flex flex-wrap gap-2">
			<Input
				v-model="search"
				:icon="SearchIcon"
				type="text"
				:placeholder="formatMessage(messages.search)"
				clearable
				wrapper-class="min-w-[16rem] flex-1"
			/>
			<Button @click="openNewGroup">
				<SquarePlusIcon />
				{{ formatMessage(messages.newGroup) }}
			</Button>
			<Button type="colored" color="brand" @click="showCreationModal?.()">
				<PlusIcon />
				{{ formatMessage(messages.newInstance) }}
			</Button>
		</div>
		<div class="flex flex-wrap items-center gap-2">
			<SortMenu />
			<div class="mx-2 h-6 w-px bg-surface-5" />
			<FilterMenu />
			<Button
				v-if="showSyncButton"
				type="outlined"
				:disabled="syncingOriginal"
				class="ml-auto"
				@click="handleSyncOriginal"
			>
				<RefreshCwIcon
					v-if="originalInfo?.is_currently_linked"
					:class="syncingOriginal ? 'animate-spin' : ''"
					aria-hidden="true"
				/>
				<LinkIcon v-else aria-hidden="true" />
				{{ syncButtonLabel }}
			</Button>
		</div>
		<Admonition
			v-if="pendingRestart"
			type="info"
			:header="restartTexts.title"
			:body="restartTexts.body"
		>
			<template #actions>
				<Button type="colored" color="brand" @click="restartNow">
					<RefreshCwIcon aria-hidden="true" />
					{{ restartTexts.action }}
				</Button>
			</template>
		</Admonition>
	</div>
	<NewGroupModal />
</template>
