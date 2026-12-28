<script setup lang="ts">
import {
	CompassIcon,
	CurseForgeIcon,
	ExternalIcon,
	GlobeIcon,
	MoreVerticalIcon,
	RefreshCwIcon,
} from '@modrinth/assets'
import type { ButtonMenuOption, ServerSetupModalHandle } from '@modrinth/ui'
import {
	BrowseInstallHeader,
	BrowsePageLayout,
	BrowseSidebar,
	ContextMenu,
	defineMessages,
	injectNotificationManager,
	LegacyBrowseSidebar,
	NavTabs,
	ServerInstallSetupModal,
	ServerInstallVersionModal,
	TeleportOverflowMenu,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { useAppSettings } from '@/composables/use-app-settings.ts'
import InstanceHeaderBadges from '@/features/instances/InstanceHeaderBadges.vue'
import InstanceMetadataItems from '@/features/instances/InstanceMetadataItems.vue'
import { cfCreateDesktopShortcut } from '@/helpers/curseforge'
import { get_loader_versions as getLoaderManifest } from '@/helpers/metadata'
import { syncAllPacksAndImportCurseForge } from '@/helpers/pack-sync'
import i18n from '@/i18n.config'

import StickyBrowseHeader from '../StickyBrowseHeader.vue'
import { useAppBrowseManager, useBrowseTags } from '../use-app-browse-manager'
import { useAppBrowseTargets } from '../use-app-browse-targets'

const messages = defineMessages({
	projectActionsLabel: {
		id: 'app.browse.project-actions.label',
		defaultMessage: 'Project actions',
	},
})

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const queryClient = useQueryClient()
const route = useRoute()
const router = useRouter()
const appSettings = useAppSettings()

const sourceTabs = [
	{ label: 'Modrinth', href: '#modrinth', icon: CompassIcon },
	{ label: 'CurseForge', href: '#curseforge', icon: CurseForgeIcon },
]
const isRuBrowse = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))
const syncingPacks = ref(false)
const creatingShortcut = ref(false)

const browseMoreActions = computed<ButtonMenuOption[]>(() => [
	{
		id: 'sync-packs',
		label: isRuBrowse.value ? 'Синхронизировать паки' : 'Sync packs',
		icon: RefreshCwIcon,
		disabled: syncingPacks.value,
		action: () => void handleBrowseSyncPacks(),
	},
	{
		id: 'desktop-shortcut',
		label: isRuBrowse.value ? 'Ярлык на рабочий стол' : 'Create desktop shortcut',
		icon: ExternalIcon,
		disabled: creatingShortcut.value,
		action: () => void handleBrowseCreateShortcut(),
	},
])

function handleSourceTabClick(index: number) {
	if (index !== 1) return
	const typeParam = String(route.params.projectType ?? 'modpack')
	const targetType = ['modpack', 'mod', 'resourcepack', 'shader'].includes(typeParam)
		? typeParam
		: 'modpack'
	void router.push({
		path: `/curseforge/${targetType}`,
		query: route.query.i ? { i: String(route.query.i) } : undefined,
	})
}

async function handleBrowseSyncPacks() {
	if (syncingPacks.value) return
	syncingPacks.value = true
	try {
		const { syncedCount, importedCount } = await syncAllPacksAndImportCurseForge()
		await queryClient.invalidateQueries({ queryKey: ['instances'] })
		const text = isRuBrowse.value
			? importedCount > 0
				? `Обновлено сборок: ${syncedCount}, импортировано из CurseForge: ${importedCount}.`
				: `Проверены и синхронизированы файлы в ${syncedCount} сборках.`
			: importedCount > 0
				? `Synced ${syncedCount} instance(s) and imported ${importedCount} from CurseForge App.`
				: `Verified and synced content across ${syncedCount} instance(s).`
		addNotification({
			title: isRuBrowse.value ? 'Паки синхронизированы' : 'Packs synchronized',
			text,
			type: 'success',
		})
	} catch (error) {
		handleError(error)
	} finally {
		syncingPacks.value = false
	}
}

async function handleBrowseCreateShortcut() {
	if (creatingShortcut.value) return
	creatingShortcut.value = true
	try {
		const path = await cfCreateDesktopShortcut()
		addNotification({
			title: isRuBrowse.value ? 'Ярлык создан на рабочем столе' : 'Desktop shortcut created',
			text: path || 'Mylaris Launcher.lnk',
			type: 'success',
		})
	} catch (error) {
		handleError(error)
	} finally {
		creatingShortcut.value = false
	}
}

const setupModal = ref<ServerSetupModalHandle | null>(null)
const browseTags = useBrowseTags()
const targets = useAppBrowseTargets({ setupModal })
const { active, server, target } = targets
const { instance } = targets.instanceTarget
const { serverInstall } = server

await Promise.all([browseTags.ready(), targets.ready()])

const { contextMenuRef } = useAppBrowseManager({ tags: browseTags.tags, targets })
</script>

<template>
	<div class="flex flex-col gap-4 p-6">
		<div
			v-if="!server.isServerContext.value && !route.query.wid"
			class="flex flex-wrap items-center justify-between gap-3"
		>
			<NavTabs
				mode="local"
				:active-index="0"
				:links="sourceTabs"
				@tab-click="handleSourceTabClick"
			/>
			<TeleportOverflowMenu
				type="quiet"
				:label="isRuBrowse ? 'Дополнительные действия' : 'More actions'"
				:tooltip="isRuBrowse ? 'Дополнительные действия' : 'More actions'"
				:options="browseMoreActions"
			>
				<MoreVerticalIcon />
			</TeleportOverflowMenu>
		</div>
		<StickyBrowseHeader v-if="target" class="mb-2">
			<BrowseInstallHeader
				:target="target"
				:selection="serverInstall.selection"
				:skip-leave-prompt="appSettings.skipNonEssentialWarnings"
			>
				<template v-if="!server.isServerContext.value && instance" #badges>
					<InstanceHeaderBadges :instance="instance" />
				</template>
				<template v-if="!server.isServerContext.value && instance" #metadata>
					<InstanceMetadataItems
						:instance="instance"
						:show-instance-play-time="appSettings.showPlayTime"
					/>
				</template>
			</BrowseInstallHeader>
		</StickyBrowseHeader>
		<BrowsePageLayout dense sidebar-to="#sidebar-teleport-target">
			<template v-if="active" #sidebar>
				<BrowseSidebar
					v-if="appSettings.getFeatureFlag('filter_sidebar_redesign')"
					:locked-by="target?.name"
				/>
				<LegacyBrowseSidebar v-else layout="app" />
			</template>
			<template #after>
				<ContextMenu ref="contextMenuRef" :label="formatMessage(messages.projectActionsLabel)">
					<template #open_link="{ option }">
						<GlobeIcon /> {{ option.label }} <ExternalIcon />
					</template>
				</ContextMenu>
			</template>
		</BrowsePageLayout>
		<ServerInstallSetupModal
			v-if="server.isServerContext.value"
			ref="setupModal"
			:server-install="serverInstall"
			:get-project-versions="server.getServerProjectVersions"
			:get-loader-manifest="getLoaderManifest"
		/>
		<ServerInstallVersionModal
			v-if="server.isServerContext.value"
			:server-install="serverInstall"
		/>
	</div>
</template>
