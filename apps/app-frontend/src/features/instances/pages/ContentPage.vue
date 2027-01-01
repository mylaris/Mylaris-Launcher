<template>
	<ReadyTransition :pending="loading">
		<div
			v-if="!isServerInstance && !isSharedMember && !isContentLocked && !instance.quarantined"
			class="mb-3 flex items-center justify-end"
		>
			<Button
				type="outlined"
				size="sm"
				@click="unifiedUpdateModal?.open(instance.id, () => installedItems)"
			>
				<RefreshCwIcon class="size-4" />
				{{
					isRu
						? 'Обновить всё (Modrinth + CurseForge)'
						: 'Update all (Modrinth + CurseForge)'
				}}
			</Button>
		</div>
		<ContentPageLayout :highlighted-item-id="highlightedItemId">
			<template #modals="{ switchVersion }">
				<SyncedContentModal ref="syncedContentModal" />
				<UnknownFileWarningModal
					ref="unknownFileWarningModal"
					mode="mod"
					:file-name="unknownFileName"
					:offer-sandbox="offerSandbox"
					@cancel="resolveUnknownFileWarning(false)"
					@continue="handleUnknownFileContinue"
					@sandbox="handleUnknownFileSandbox"
				/>
				<ManagedContentModal
					ref="managedContentModal"
					:header="managedContentModalHeader"
					:source-name="managed?.card.manager.name"
					:source-icon-url="managed?.card.manager.iconUrl"
					:enable-toggle="!isServerInstance && !isSharedMember && !isContentLocked"
					:action-disabled="isBlocking || isInstanceBusy"
					override-files
					:get-overflow-options="menu"
					:switch-version="
						isServerInstance || isSharedMember || isContentLocked ? undefined : switchVersion
					"
					@update:enabled="toggleManagedItem"
					@bulk:enable="(items) => toggleManagedItems(items, true)"
					@bulk:disable="(items) => toggleManagedItems(items, false)"
				/>
				<ConfirmDisableModal
					ref="managedDisableConfirmModal"
					:count="pendingManagedDisableItems.length"
					item-type="project"
					:warning="policy.disableWarning(pendingManagedDisableItems)"
					:action-disabled="isInstanceBusy"
					@disable="confirmManagedDisable"
				/>
				<ExportModal
					v-if="installedItems.length > 0 && !instance.quarantined"
					ref="exportModal"
					:instance="instance"
				/>
				<UnifiedModUpdateModal ref="unifiedUpdateModal" />
			</template>
		</ContentPageLayout>
	</ReadyTransition>
</template>

<script setup lang="ts">
import { RefreshCwIcon } from '@modrinth/assets'
import {
	Button,
	ConfirmDisableModal,
	ContentPageLayout,
	ManagedContentModal,
	provideContentManager,
	ReadyTransition,
	UnknownFileWarningModal,
} from '@modrinth/ui'
import { computed, ref } from 'vue'

import ExportModal from '@/components/ui/ExportModal.vue'
import SyncedContentModal from '@/components/ui/instance/SyncedContentModal.vue'
import UnifiedModUpdateModal from '@/components/ui/modal/UnifiedModUpdateModal.vue'
import { useInstanceContentManager } from '@/features/instances/content/use-instance-content-manager'
import i18n from '@/i18n.config'

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))
const unifiedUpdateModal = ref<InstanceType<typeof UnifiedModUpdateModal> | null>(null)

const {
	context,
	instance,
	installedItems,
	loading,
	highlightedItemId,
	isInstanceBusy,
	isContentLocked,
	isSharedMember,
	isServerInstance,
	isBlocking,
	policy,
	syncedContentModal,
	managedContentModal,
	managedState,
	upload,
	menu,
} = useInstanceContentManager()

provideContentManager(context)

const {
	managedDisableConfirmModal,
	pendingManagedDisableItems,
	managed,
	managedContentModalHeader,
	toggleManagedItem,
	toggleManagedItems,
	confirmManagedDisable,
} = managedState

const {
	unknownFileWarningModal,
	unknownFileName,
	offerSandbox,
	resolveUnknownFileWarning,
	handleUnknownFileContinue,
	handleUnknownFileSandbox,
} = upload

const exportModal = ref(null)
</script>
