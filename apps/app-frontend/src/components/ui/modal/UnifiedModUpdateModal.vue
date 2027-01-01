<template>
	<NewModal
		ref="modal"
		:header="isRu ? 'Обновление модов (Modrinth + CurseForge)' : 'Update mods (Modrinth + CurseForge)'"
		max-width="760px"
	>
		<div class="flex flex-col gap-4">
			<div v-if="loading" class="flex items-center justify-center gap-3 py-10 text-secondary">
				<SpinnerIcon class="size-5 animate-spin text-brand" />
				<span>
					{{
						isRu
							? 'Проверяем обновления на Modrinth и CurseForge...'
							: 'Checking for updates on Modrinth and CurseForge...'
					}}
				</span>
			</div>

			<Admonition
				v-else-if="loadError"
				type="critical"
				:header="isRu ? 'Ошибка проверки' : 'Update check failed'"
			>
				{{ loadError }}
			</Admonition>

			<template v-else>
				<Admonition
					v-if="cfSkippedReason"
					type="warning"
					:header="isRu ? 'CurseForge пропущен' : 'CurseForge skipped'"
				>
					{{ cfSkippedReason }}
				</Admonition>

				<div
					v-if="entries.length === 0"
					class="card-surface flex flex-col items-center gap-2 rounded-xl border border-surface-5 bg-surface-2 px-6 py-10 text-center shadow-none"
				>
					<CheckCircleIcon class="size-8 text-brand" />
					<span class="font-semibold text-contrast">
						{{ isRu ? 'Все моды уже актуальны' : 'All mods are up to date' }}
					</span>
					<span class="text-xs text-secondary">
						{{
							isRu
								? 'Новых совместимых обновлений на Modrinth и CurseForge не найдено.'
								: 'No newer compatible updates were found on Modrinth or CurseForge.'
						}}
					</span>
				</div>

				<template v-else>
					<div class="flex flex-wrap items-center justify-between gap-2 text-xs text-secondary">
						<label class="flex cursor-pointer items-center gap-2 font-medium text-contrast">
							<input
								type="checkbox"
								class="accent-[var(--color-brand)]"
								:checked="allSelected"
								:disabled="applying"
								@change="toggleAll"
							/>
							{{
								isRu
									? `Выбрать все (${selectedCount} из ${entries.length})`
									: `Select all (${selectedCount} of ${entries.length})`
							}}
						</label>
						<span>
							{{
								isRu
									? `Modrinth: ${mrCount} · CurseForge: ${cfCount}`
									: `Modrinth: ${mrCount} · CurseForge: ${cfCount}`
							}}
						</span>
					</div>

					<div class="flex max-h-[380px] flex-col gap-2 overflow-y-auto pr-1">
						<label
							v-for="entry in entries"
							:key="entry.key"
							class="card-surface flex cursor-pointer items-center gap-3 rounded-xl border border-surface-5 bg-surface-2 p-3 shadow-none transition-colors hover:border-brand"
						>
							<input
								v-model="entry.selected"
								type="checkbox"
								class="shrink-0 accent-[var(--color-brand)]"
								:disabled="applying"
							/>
							<div class="flex min-w-0 flex-1 flex-col gap-0.5">
								<div class="flex flex-wrap items-center gap-2">
									<span class="truncate text-sm font-semibold text-contrast">
										{{ entry.name }}
									</span>
									<span
										class="rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide"
										:class="
											entry.source === 'modrinth'
												? 'bg-highlight-green text-green'
												: 'bg-highlight-orange text-orange'
										"
									>
										{{ entry.source === 'modrinth' ? 'Modrinth' : 'CurseForge' }}
									</span>
								</div>
								<span class="truncate font-mono text-[11px] text-secondary">
									{{ entry.currentLabel }} -&gt; {{ entry.targetLabel }}
								</span>
							</div>
						</label>
					</div>

					<div
						v-if="blockedFiles.length > 0"
						class="card-surface flex flex-col gap-2 rounded-xl border border-orange bg-surface-2 p-3 shadow-none"
					>
						<span class="text-xs font-semibold text-orange">
							{{
								isRu
									? 'Файлы, требующие ручной загрузки с CurseForge:'
									: 'Files requiring manual download from CurseForge:'
							}}
						</span>
						<a
							v-for="bf in blockedFiles"
							:key="bf.fileId"
							:href="bf.downloadPageUrl"
							target="_blank"
							rel="noopener noreferrer"
							class="truncate text-xs text-brand underline"
						>
							{{ bf.fileName }}
						</a>
					</div>
				</template>
			</template>
		</div>

		<template #actions>
			<div class="flex justify-end gap-2">
				<Button type="outlined" :disabled="applying" @click="modal?.hide()">
					<XIcon />
					{{ isRu ? 'Закрыть' : 'Close' }}
				</Button>
				<Button
					v-if="entries.length > 0"
					type="colored"
					color="brand"
					:disabled="applying || selectedCount === 0 || loading"
					@click="applySelected"
				>
					<SpinnerIcon v-if="applying" class="animate-spin" />
					<DownloadIcon v-else />
					{{
						applying
							? isRu
								? 'Обновление...'
								: 'Updating...'
							: isRu
								? `Обновить выбранные (${selectedCount})`
								: `Update selected (${selectedCount})`
					}}
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import { CheckCircleIcon, DownloadIcon, SpinnerIcon, XIcon } from '@modrinth/assets'
import { Admonition, Button, injectNotificationManager, NewModal } from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import { instanceKeys } from '@/features/instances/queries'
import {
	type CfBlockedFile,
	cfApplyInstanceModUpdates,
	cfCheckInstanceModUpdates,
	type CfModUpdateSelection,
} from '@/helpers/curseforge'
import { refresh_content_updates, update_project } from '@/helpers/instance'
import i18n from '@/i18n.config'

interface UpdateEntry {
	key: string
	source: 'modrinth' | 'curseforge'
	name: string
	filePath: string
	currentLabel: string
	targetLabel: string
	selected: boolean
	cfModId?: number
	cfNewFileId?: number
}

const { addNotification, handleError } = injectNotificationManager()
const queryClient = useQueryClient()
const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const loading = ref(false)
const applying = ref(false)
const loadError = ref<string | null>(null)
const cfSkippedReason = ref<string | null>(null)
const activeInstanceId = ref('')
const entries = ref<UpdateEntry[]>([])
const blockedFiles = ref<CfBlockedFile[]>([])

const selectedCount = computed(() => entries.value.filter((e) => e.selected).length)
const allSelected = computed(
	() => entries.value.length > 0 && entries.value.every((e) => e.selected),
)
const mrCount = computed(() => entries.value.filter((e) => e.source === 'modrinth').length)
const cfCount = computed(() => entries.value.filter((e) => e.source === 'curseforge').length)

function toggleAll(event: Event) {
	const checked = (event.target as HTMLInputElement).checked
	for (const entry of entries.value) {
		entry.selected = checked
	}
}

function normalizeRelPath(path: string): string {
	return path.replace(/\\/g, '/').toLowerCase()
}

async function open(
	instanceId: string,
	getModrinthItems: () => Array<{
		file_name: string
		file_path?: string
		project?: { title?: string } | null
		version?: { version_number?: string } | null
		has_update: boolean
		update_version_id: string | null
	}>,
) {
	activeInstanceId.value = instanceId
	loading.value = true
	applying.value = false
	loadError.value = null
	cfSkippedReason.value = null
	entries.value = []
	blockedFiles.value = []
	modal.value?.show()

	try {
		const [, cfRes] = await Promise.all([
			refresh_content_updates(instanceId).then(() =>
				queryClient.refetchQueries({ queryKey: instanceKeys.content(instanceId) }),
			),
			cfCheckInstanceModUpdates(instanceId),
		])

		cfSkippedReason.value = cfRes.skippedReason ?? null

		const combined: UpdateEntry[] = []
		const seenPaths = new Set<string>()

		for (const item of getModrinthItems()) {
			if (!item.has_update || !item.update_version_id) continue
			const filePath = item.file_path ?? `mods/${item.file_name}`
			seenPaths.add(normalizeRelPath(filePath))
			combined.push({
				key: `mr:${filePath}`,
				source: 'modrinth',
				name: item.project?.title || item.file_name,
				filePath,
				currentLabel: item.version?.version_number || item.file_name,
				targetLabel: item.update_version_id,
				selected: true,
			})
		}

		for (const cf of cfRes.updates) {
			if (seenPaths.has(normalizeRelPath(cf.currentRelPath))) continue
			combined.push({
				key: `cf:${cf.modId}:${cf.currentFileId}`,
				source: 'curseforge',
				name: cf.modName,
				filePath: cf.currentRelPath,
				currentLabel: cf.currentFileName,
				targetLabel: cf.latestFileName || cf.latestDisplayName,
				selected: true,
				cfModId: cf.modId,
				cfNewFileId: cf.latestFileId,
			})
		}

		combined.sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()))
		entries.value = combined
	} catch (error) {
		loadError.value = error instanceof Error ? error.message : String(error)
	} finally {
		loading.value = false
	}
}

defineExpose({ open })

async function applySelected() {
	if (applying.value || !activeInstanceId.value) return
	const selected = entries.value.filter((e) => e.selected)
	if (selected.length === 0) return

	applying.value = true
	blockedFiles.value = []

	let updatedTotal = 0
	let failedTotal = 0

	try {
		const mrEntries = selected.filter((e) => e.source === 'modrinth')
		const cfSelections: CfModUpdateSelection[] = selected
			.filter((e) => e.source === 'curseforge' && e.cfModId && e.cfNewFileId)
			.map((e) => ({
				modId: e.cfModId!,
				oldRelPath: e.filePath,
				newFileId: e.cfNewFileId!,
			}))

		for (const entry of mrEntries) {
			try {
				await update_project(activeInstanceId.value, entry.filePath)
				updatedTotal++
			} catch {
				failedTotal++
			}
		}

		if (cfSelections.length > 0) {
			const cfRes = await cfApplyInstanceModUpdates(activeInstanceId.value, cfSelections)
			updatedTotal += cfRes.updatedCount
			failedTotal += cfRes.failed.length
			blockedFiles.value = cfRes.blockedFiles
		}

		await queryClient.invalidateQueries({ queryKey: instanceKeys.content(activeInstanceId.value) })

		addNotification({
			type: failedTotal > 0 ? 'warning' : 'success',
			title: isRu.value ? 'Обновление завершено' : 'Updates finished',
			text: isRu.value
				? `Обновлено: ${updatedTotal}${failedTotal > 0 ? `, ошибок: ${failedTotal}` : ''}`
				: `Updated: ${updatedTotal}${failedTotal > 0 ? `, failed: ${failedTotal}` : ''}`,
		})

		if (blockedFiles.value.length === 0) {
			modal.value?.hide()
		}
	} catch (error) {
		handleError(error)
	} finally {
		applying.value = false
	}
}
</script>
