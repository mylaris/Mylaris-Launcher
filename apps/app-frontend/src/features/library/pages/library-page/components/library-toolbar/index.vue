<script setup lang="ts">
import { ImageIcon, LinkIcon, PlusIcon, RefreshCwIcon, SquarePlusIcon } from '@modrinth/assets'
import {
	Admonition,
	Button,
	commonMessages,
	defineMessages,
	groupingMessages,
	IconButton,
	injectNotificationManager,
	ListToolbar,
	type ToolbarTab,
	ToolbarTabs,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import { useLibraryCustomization } from '@/composables/use-library-customization'
import { injectInstanceCreation } from '@/features/instances/instance-creation-context'
import { instanceKeys } from '@/features/instances/queries'
import { restartApp } from '@/helpers/utils.js'
import i18n from '@/i18n.config'
import {
	detectOriginalLauncher,
	getOriginalInstanceSyncStatus,
	linkOriginalLauncher,
	syncOriginalLauncherInstances,
} from '@/platform/app-lib/settings/commands'

import {
	injectLibraryActions,
	injectLibrarySelection,
	injectLibraryView,
} from '../../library-context'
import type { LibraryTab } from '../../types'
import GroupMenu from './group-menu.vue'
import SortMenu from './sort-menu.vue'
import { useLibraryFilterCategories } from './use-library-filter-categories'

const { search, filters, activeTab, tabInstances, groupsLoaded } = injectLibraryView()

const showingEmptyStateCta = computed(
	() => groupsLoaded.value && activeTab.value !== 'available' && tabInstances.value.length === 0,
)
const { selectedInstanceIds } = injectLibrarySelection()
const instanceCreation = injectInstanceCreation()
const { openNewGroupModal } = injectLibraryActions()
const filterCategories = useLibraryFilterCategories()
const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const queryClient = useQueryClient()

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))
const customization = useLibraryCustomization()
const syncingOriginal = ref(false)
const pendingRestart = ref(false)

const originalStatusQuery = useQuery({
	queryKey: ['original-launcher-status'],
	queryFn: async () => {
		const [info, status] = await Promise.all([
			detectOriginalLauncher(),
			getOriginalInstanceSyncStatus(),
		])
		return { info, status }
	},
	staleTime: 5 * 60_000,
	networkMode: 'always',
	retry: false,
})

const originalInfo = computed(() => originalStatusQuery.data.value?.info ?? null)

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

async function refreshOriginalStatus() {
	await queryClient.invalidateQueries({ queryKey: ['original-launcher-status'] })
}

async function handleSyncOriginal() {
	if (!originalInfo.value?.path || syncingOriginal.value) return
	syncingOriginal.value = true
	try {
		if (originalInfo.value.is_currently_linked) {
			const res = await syncOriginalLauncherInstances(true)
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: instanceKeys.all }),
				refreshOriginalStatus(),
			])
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
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: instanceKeys.all }),
				refreshOriginalStatus(),
			])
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
const messages = defineMessages({
	tabsLabel: { id: 'app.library.tabs.label', defaultMessage: 'Library sections' },
	availableTab: { id: 'app.library.tabs.cloud', defaultMessage: 'Cloud' },
	searchLabel: { id: 'app.library.search.label', defaultMessage: 'Search instances' },
	searchPlaceholder: {
		id: 'app.library.search.instances-placeholder',
		defaultMessage: 'Search {count, plural, one {# instance} other {# instances}}...',
	},
})

const tabs = computed<ToolbarTab<LibraryTab>[]>(() => [
	{ value: 'installed', label: formatMessage(commonMessages.installedLabel) },
	{ value: 'available', label: formatMessage(messages.availableTab) },
])

const searchPlaceholder = computed(() =>
	formatMessage(messages.searchPlaceholder, { count: tabInstances.value.length }),
)

function openNewGroup(event: MouseEvent) {
	openNewGroupModal(selectedInstanceIds.value, event)
}
</script>

<template>
	<div class="flex flex-col gap-4">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<ToolbarTabs v-model="activeTab" :tabs="tabs" :label="formatMessage(messages.tabsLabel)" />
			<div class="ml-auto flex flex-wrap gap-2">
				<IconButton
					v-if="showSyncButton"
					v-tooltip="syncButtonLabel"
					type="outlined"
					size="lg"
					:label="syncButtonLabel"
					:disabled="syncingOriginal"
					@click="handleSyncOriginal"
				>
					<RefreshCwIcon
						v-if="originalInfo?.is_currently_linked"
						:class="syncingOriginal ? 'animate-spin' : ''"
						aria-hidden="true"
					/>
					<LinkIcon v-else aria-hidden="true" />
				</IconButton>
				<Button
					v-if="activeTab === 'installed' && tabInstances.length > 0"
					type="outlined"
					size="lg"
					@click="openNewGroup"
				>
					<SquarePlusIcon aria-hidden="true" />
					{{ formatMessage(groupingMessages.newGroup) }}
				</Button>
				<Button
					v-if="!showingEmptyStateCta"
					type="colored"
					color="brand"
					size="lg"
					@click="instanceCreation.showCreationModal()"
				>
					<PlusIcon aria-hidden="true" />
					{{ formatMessage(commonMessages.newInstanceButton) }}
				</Button>
			</div>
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
		<ListToolbar
			v-if="tabInstances.length > 0"
			v-model:search="search"
			v-model:filters="filters"
			:search-label="formatMessage(messages.searchLabel)"
			:search-placeholder="searchPlaceholder"
			:filter-categories="filterCategories"
		>
			<template #controls>
				<Button
					v-if="activeTab === 'installed'"
					:type="customization.wideCoverCards ? 'colored' : 'outlined'"
					:color="customization.wideCoverCards ? 'brand' : undefined"
					size="md"
					@click="customization.wideCoverCards = !customization.wideCoverCards"
				>
					<ImageIcon class="size-4" aria-hidden="true" />
					{{ isRu ? 'Широкие обложки' : 'Wide covers' }}
				</Button>
				<SortMenu />
				<GroupMenu />
			</template>
		</ListToolbar>
		<div
			v-if="
				tabInstances.length > 0 &&
				(customization.tags.length > 0 || customization.activeTagIds.length > 0)
			"
			class="flex flex-wrap items-center gap-1.5"
		>
			<span class="mr-1 text-xs font-medium text-secondary">
				{{ isRu ? 'Теги:' : 'Tags:' }}
			</span>
			<button
				v-for="tag in customization.tags"
				:key="tag.id"
				type="button"
				class="inline-flex items-center gap-1.5 rounded-lg border border-solid px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer"
				:style="{
					backgroundColor: customization.activeTagIds.includes(tag.id)
						? `${tag.color}33`
						: 'var(--surface-2)',
					borderColor: customization.activeTagIds.includes(tag.id)
						? tag.color
						: 'var(--surface-4)',
					color: 'var(--color-contrast)',
				}"
				@click="customization.toggleActiveTagFilter(tag.id)"
			>
				<span
					class="size-2 rounded-full"
					:style="{ backgroundColor: tag.color }"
				/>
				{{ tag.label }}
			</button>
			<button
				v-if="customization.activeTagIds.length > 0"
				type="button"
				class="rounded-lg border border-solid border-surface-4 bg-transparent px-2 py-1 text-xs font-medium text-secondary hover:bg-surface-3 hover:text-contrast cursor-pointer"
				@click="customization.clearActiveTagFilter()"
			>
				{{ isRu ? 'Сбросить' : 'Clear' }}
			</button>
		</div>
	</div>
</template>
