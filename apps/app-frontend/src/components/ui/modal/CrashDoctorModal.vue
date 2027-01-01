<template>
	<NewModal
		ref="modal"
		:header="isRu ? 'Crash Doctor — диагностика краша' : 'Crash Doctor — crash diagnostics'"
		fade="danger"
		max-width="760px"
	>
		<div class="flex flex-col gap-4">
			<div v-if="loading" class="flex items-center justify-center gap-3 py-10 text-secondary">
				<SpinnerIcon class="size-5 animate-spin text-brand" />
				<span>{{ isRu ? 'Анализируем логи и список модов...' : 'Analyzing logs and mod list...' }}</span>
			</div>

			<Admonition v-else-if="loadError" type="critical" :header="isRu ? 'Ошибка анализа' : 'Analysis failed'">
				{{ loadError }}
			</Admonition>

			<template v-else-if="analysis">
				<div
					class="card-surface flex flex-wrap items-center justify-between gap-3 rounded-xl border border-surface-5 bg-surface-2 p-3.5 shadow-none"
				>
					<div class="flex min-w-0 flex-col gap-0.5">
						<span class="truncate text-base font-semibold text-contrast">
							{{ analysis.instanceName }}
						</span>
						<span class="text-xs text-secondary">
							<template v-if="analysis.exitCode !== null">
								{{ isRu ? `Код выхода: ${analysis.exitCode}` : `Exit code: ${analysis.exitCode}` }}
								·
							</template>
							{{
								isRu
									? `RAM: ${analysis.currentMemoryMb} МБ / ${analysis.systemTotalMemoryMb} МБ`
									: `RAM: ${analysis.currentMemoryMb} MB / ${analysis.systemTotalMemoryMb} MB`
							}}
						</span>
					</div>
					<Button
						type="outlined"
						size="sm"
						:disabled="uploading"
						@click="handleUploadMclogs"
					>
						<SpinnerIcon v-if="uploading" class="animate-spin" />
						<UploadIcon v-else />
						{{ isRu ? 'Загрузить на mclo.gs' : 'Upload to mclo.gs' }}
					</Button>
				</div>

				<div
					v-if="uploadResult"
					class="card-surface flex flex-wrap items-center justify-between gap-2 rounded-xl border border-brand bg-surface-2 px-3.5 py-2.5 text-sm shadow-none"
				>
					<span class="min-w-0 truncate text-contrast">
						{{ isRu ? 'Ссылка скопирована:' : 'Link copied:' }}
						<strong class="ml-1 font-mono text-brand">{{ uploadResult.url }}</strong>
					</span>
					<Button type="outlined" size="sm" @click="copyUploadUrl">
						<ClipboardCopyIcon />
						{{ isRu ? 'Копировать' : 'Copy' }}
					</Button>
				</div>

				<p class="m-0 text-xs text-secondary">
					{{
						isRu
							? 'Перед загрузкой на mclo.gs токены Minecraft/Modrinth и имя пользователя в путях автоматически редактируются.'
							: 'Minecraft/Modrinth tokens and your OS username in file paths are automatically redacted before uploading to mclo.gs.'
					}}
				</p>

				<div class="flex max-h-[380px] flex-col gap-3 overflow-y-auto pr-1">
					<div
						v-for="finding in analysis.findings"
						:key="finding.id"
						class="card-surface flex flex-col gap-2.5 rounded-xl border border-surface-5 bg-surface-2 p-3.5 shadow-none"
					>
						<div class="flex items-start justify-between gap-3">
							<div class="flex flex-col gap-1">
								<div class="flex flex-wrap items-center gap-2">
									<span
										class="rounded-full px-2 py-0.5 text-[11px] font-semibold uppercase tracking-wide"
										:class="severityClass(finding.severity)"
									>
										{{ severityLabel(finding.severity) }}
									</span>
									<h3 class="m-0 text-sm font-semibold text-contrast">
										{{ finding.title }}
									</h3>
								</div>
								<p class="m-0 text-xs leading-relaxed text-secondary">
									{{ finding.description }}
								</p>
							</div>
						</div>

						<pre
							v-if="finding.evidence"
							class="m-0 overflow-x-auto rounded-lg bg-bg px-2.5 py-2 font-mono text-[11px] text-secondary"
						>{{ finding.evidence }}</pre>

						<div v-if="finding.culpritMods.length > 0" class="flex flex-wrap items-center gap-1.5">
							<span class="text-xs font-medium text-secondary">
								{{ isRu ? 'Подозреваемые моды:' : 'Suspected mods:' }}
							</span>
							<span
								v-for="mod in finding.culpritMods"
								:key="mod"
								class="rounded-md bg-bg px-2 py-0.5 font-mono text-[11px] text-contrast"
							>
								{{ mod }}
							</span>
						</div>

						<div v-if="finding.actions.length > 0" class="flex flex-wrap gap-2 pt-0.5">
							<Button
								v-for="(action, idx) in finding.actions"
								:key="idx"
								:type="action.type === 'increaseRam' || action.type === 'disableMod' ? 'colored' : 'outlined'"
								:color="action.type === 'disableMod' ? 'red' : 'brand'"
								size="sm"
								:disabled="busyAction !== null"
								@click="runAction(action)"
							>
								{{ actionLabel(action) }}
							</Button>
						</div>
					</div>

					<div
						v-if="analysis.modDiff.length > 0"
						class="card-surface flex flex-col gap-2 rounded-xl border border-surface-5 bg-surface-2 p-3.5 shadow-none"
					>
						<h3 class="m-0 text-sm font-semibold text-contrast">
							{{
								isRu
									? `Изменения модов с прошлого запуска (${analysis.modDiff.length})`
									: `Mod changes since previous launch (${analysis.modDiff.length})`
							}}
						</h3>
						<div class="flex flex-wrap gap-1.5">
							<span
								v-for="entry in analysis.modDiff.slice(0, 16)"
								:key="`${entry.status}-${entry.fileName}`"
								class="rounded-md px-2 py-0.5 font-mono text-[11px]"
								:class="diffClass(entry.status)"
							>
								{{ diffPrefix(entry.status) }} {{ entry.fileName }}
							</span>
						</div>
					</div>

					<div
						v-if="analysis.artifacts.length > 0"
						class="card-surface flex flex-col gap-2 rounded-xl border border-surface-5 bg-surface-2 p-3.5 shadow-none"
					>
						<h3 class="m-0 text-sm font-semibold text-contrast">
							{{ isRu ? 'Диагностические файлы' : 'Diagnostic files' }}
						</h3>
						<div class="flex flex-wrap gap-2">
							<Button
								v-for="artifact in analysis.artifacts"
								:key="artifact.fullPath"
								type="outlined"
								size="sm"
								@click="openFile(artifact.fullPath)"
							>
								{{ artifact.fileName }}
							</Button>
						</div>
					</div>

					<details v-if="analysis.primaryLogExcerpt" class="rounded-xl border border-surface-5 bg-surface-2 p-3">
						<summary class="cursor-pointer text-xs font-semibold text-contrast">
							{{ isRu ? 'Фрагмент лога (отредактированный)' : 'Log excerpt (redacted)' }}
						</summary>
						<pre
							class="m-0 mt-2 max-h-48 overflow-auto rounded-lg bg-bg p-2.5 font-mono text-[11px] leading-snug text-secondary"
						>{{ analysis.primaryLogExcerpt }}</pre>
					</details>
				</div>
			</template>
		</div>

		<template #actions>
			<div class="flex justify-end gap-2">
				<Button type="outlined" @click="modal?.hide()">
					<XIcon />
					{{ isRu ? 'Закрыть' : 'Close' }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import { ClipboardCopyIcon, SpinnerIcon, UploadIcon, XIcon } from '@modrinth/assets'
import { Admonition, Button, injectNotificationManager, NewModal } from '@modrinth/ui'
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'

import {
	analyzeCrash,
	type CrashAction,
	type CrashReportAnalysis,
	type CrashSeverity,
	type MclogsUploadResult,
	openCrashLogFile,
	uploadCrashLogsToMclogs,
} from '@/helpers/crash-doctor'
import { edit, toggle_disable_project } from '@/helpers/instance'
import i18n from '@/i18n.config'

const { addNotification, handleError } = injectNotificationManager()
const router = useRouter()

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const loading = ref(false)
const loadError = ref<string | null>(null)
const analysis = ref<CrashReportAnalysis | null>(null)
const uploading = ref(false)
const uploadResult = ref<MclogsUploadResult | null>(null)
const busyAction = ref<string | null>(null)
const disabledMods = ref<Set<string>>(new Set())

async function open(instanceId: string, exitCode?: number | null) {
	loading.value = true
	loadError.value = null
	analysis.value = null
	uploadResult.value = null
	disabledMods.value = new Set()
	modal.value?.show()

	try {
		analysis.value = await analyzeCrash(instanceId, exitCode)
	} catch (error) {
		loadError.value = error instanceof Error ? error.message : String(error)
	} finally {
		loading.value = false
	}
}

defineExpose({ open })

function severityLabel(severity: CrashSeverity): string {
	if (severity === 'critical') return isRu.value ? 'Критично' : 'Critical'
	if (severity === 'warning') return isRu.value ? 'Внимание' : 'Warning'
	return isRu.value ? 'Инфо' : 'Info'
}

function severityClass(severity: CrashSeverity): string {
	if (severity === 'critical') return 'bg-highlight-red text-red'
	if (severity === 'warning') return 'bg-highlight-orange text-orange'
	return 'bg-highlight-blue text-blue'
}

function diffPrefix(status: string): string {
	if (status === 'added') return '+'
	if (status === 'removed') return '-'
	return '~'
}

function diffClass(status: string): string {
	if (status === 'added') return 'bg-highlight-green text-green'
	if (status === 'removed') return 'bg-highlight-red text-red'
	return 'bg-highlight-orange text-orange'
}

function actionLabel(action: CrashAction): string {
	switch (action.type) {
		case 'disableMod':
			if (disabledMods.value.has(action.filePath)) {
				return isRu.value ? `Отключён: ${action.fileName}` : `Disabled: ${action.fileName}`
			}
			return isRu.value ? `Отключить ${action.fileName}` : `Disable ${action.fileName}`
		case 'increaseRam':
			return isRu.value
				? `Увеличить RAM до ${action.recommendedMb} МБ`
				: `Increase RAM to ${action.recommendedMb} MB`
		case 'openLogFile':
			return isRu.value ? `Открыть ${action.label}` : `Open ${action.label}`
		case 'openInstanceSettings':
			return isRu.value ? 'Открыть настройки Java' : 'Open Java settings'
	}
}

async function runAction(action: CrashAction) {
	if (!analysis.value) return
	const instanceId = analysis.value.instanceId

	try {
		busyAction.value = action.type
		if (action.type === 'disableMod') {
			if (disabledMods.value.has(action.filePath)) return
			await toggle_disable_project(instanceId, action.filePath, false)
			const next = new Set(disabledMods.value)
			next.add(action.filePath)
			disabledMods.value = next
			addNotification({
				type: 'success',
				title: isRu.value ? 'Мод отключён' : 'Mod disabled',
				text: action.fileName,
			})
		} else if (action.type === 'increaseRam') {
			await edit(instanceId, { memory: { maximum: action.recommendedMb } })
			analysis.value.currentMemoryMb = action.recommendedMb
			addNotification({
				type: 'success',
				title: isRu.value ? 'Лимит RAM обновлён' : 'RAM limit updated',
				text: isRu.value
					? `Выделено ${action.recommendedMb} МБ для ${analysis.value.instanceName}`
					: `Allocated ${action.recommendedMb} MB for ${analysis.value.instanceName}`,
			})
		} else if (action.type === 'openLogFile') {
			await openCrashLogFile(action.path)
		} else if (action.type === 'openInstanceSettings') {
			modal.value?.hide()
			await router.push({ path: `/instance/${instanceId}`, query: { settings: 'true' } })
		}
	} catch (error) {
		handleError(error)
	} finally {
		busyAction.value = null
	}
}

async function openFile(path: string) {
	try {
		await openCrashLogFile(path)
	} catch (error) {
		handleError(error)
	}
}

async function handleUploadMclogs() {
	if (!analysis.value || uploading.value) return
	uploading.value = true
	try {
		const res = await uploadCrashLogsToMclogs(analysis.value.instanceId)
		uploadResult.value = res
		await navigator.clipboard.writeText(res.url).catch(() => undefined)
		addNotification({
			type: 'success',
			title: isRu.value ? 'Лог загружен на mclo.gs' : 'Log uploaded to mclo.gs',
			text: isRu.value ? 'Ссылка скопирована в буфер обмена.' : 'Link copied to clipboard.',
		})
	} catch (error) {
		handleError(error)
	} finally {
		uploading.value = false
	}
}

async function copyUploadUrl() {
	if (!uploadResult.value) return
	await navigator.clipboard.writeText(uploadResult.value.url).catch(() => undefined)
}
</script>
