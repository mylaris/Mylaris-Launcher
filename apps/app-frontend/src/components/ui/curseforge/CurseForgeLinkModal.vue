<template>
	<NewModal ref="modalRef" :header="m.modalHeader" max-width="720px" :on-hide="resetTransientState">
		<div class="flex flex-col gap-4 min-w-[320px] sm:min-w-[540px]">
			<div v-if="checkingKey" class="py-8 flex justify-center">
				<LoadingIndicator />
			</div>

			<Admonition v-if="!checkingKey && errorMessage" type="critical" :header="m.errorTitle">
				{{ errorMessage }}
			</Admonition>

			<Admonition v-if="!checkingKey && !keyConfigured" type="warning" :header="m.noKeyTitle">
				<div class="flex flex-col gap-3">
					<p class="m-0 text-sm text-secondary">{{ m.noKeyDesc }}</p>
					<div class="flex flex-wrap gap-2">
						<Button size="sm" type="colored" color="brand" @click="goToCurseForgeSetup">
							<CurseForgeIcon class="size-4" aria-hidden="true" />
							{{ m.goToSetupBtn }}
						</Button>
						<Button size="sm" type="outlined" @click="hide">
							{{ m.cancelBtn }}
						</Button>
					</div>
				</div>
			</Admonition>

			<template v-else-if="!checkingKey">

				<!-- Step 1: Pick a modpack -->
				<template v-if="!selectedMod">
					<div class="rounded-xl border border-solid border-surface-4 bg-surface-2 p-3.5 flex flex-col gap-2.5">
						<div class="text-xs font-semibold uppercase tracking-wide text-secondary">
							{{ m.urlSectionTitle }}
						</div>
						<div class="flex flex-wrap items-center gap-2">
							<Input
								v-model="refInput"
								:icon="LinkIcon"
								:placeholder="m.urlPlaceholder"
								wrapper-class="min-w-[240px] flex-1"
								clearable
								@keyup.enter="handleResolveRef"
							/>
							<Button
								size="sm"
								type="colored"
								color="brand"
								:loading="resolvingRef"
								:disabled="!refInput.trim() || searching"
								@click="handleResolveRef"
							>
								{{ m.resolveBtn }}
							</Button>
						</div>
					</div>

					<div class="rounded-xl border border-solid border-surface-4 bg-surface-2 p-3.5 flex flex-col gap-3">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<div class="text-xs font-semibold uppercase tracking-wide text-secondary">
								{{ m.searchSectionTitle }}
							</div>
							<Button
								v-if="instance.name.trim()"
								size="sm"
								type="outlined"
								:disabled="searching"
								@click="searchByInstanceName"
							>
								{{ m.searchByNamePrefix }} «{{ instance.name }}»
							</Button>
						</div>

						<div class="flex flex-wrap items-center gap-2">
							<Input
								v-model="searchInput"
								:icon="SearchIcon"
								:placeholder="m.searchPlaceholder"
								wrapper-class="min-w-[240px] flex-1"
								clearable
								@keyup.enter="handleSearch"
							/>
							<Button
								size="sm"
								type="outlined"
								:loading="searching"
								:disabled="!searchInput.trim() || resolvingRef"
								@click="handleSearch"
							>
								{{ m.searchBtn }}
							</Button>
						</div>

						<div v-if="searching" class="py-6 flex justify-center">
							<LoadingIndicator />
						</div>

						<div
							v-else-if="searchResults.length > 0"
							class="flex flex-col gap-2 max-h-[280px] overflow-y-auto pr-1"
						>
							<button
								v-for="mod in searchResults"
								:key="mod.id"
								type="button"
								class="w-full text-left rounded-xl border border-solid border-surface-4 bg-bg-raised px-3 py-2.5 flex items-center gap-3 cursor-pointer transition-colors hover:border-brand/70 hover:bg-surface-3"
								@click="selectModpack(mod)"
							>
								<Avatar
									:src="mod.logo?.thumbnailUrl || mod.logo?.url || undefined"
									:alt="mod.name"
									size="40px"
									class="shrink-0"
								/>
								<div class="min-w-0 flex-1">
									<div class="font-semibold text-sm text-contrast truncate">{{ mod.name }}</div>
									<div class="text-xs text-secondary truncate">
										{{ mod.authors.map((a) => a.name).join(', ') || 'CurseForge' }}
										· {{ formatDownloads(mod.downloadCount) }}
									</div>
								</div>
								<span class="text-xs font-medium text-brand shrink-0">
									{{ m.selectPackBtn }}
								</span>
							</button>
						</div>

						<div v-else-if="hasSearched" class="py-4 text-center text-sm text-secondary">
							{{ m.noSearchResults }}
						</div>
					</div>
				</template>

				<!-- Step 2: Pick currently installed file version -->
				<template v-else>
					<div class="rounded-xl border border-solid border-surface-4 bg-surface-2 px-3.5 py-3 flex items-center justify-between gap-3">
						<div class="flex items-center gap-3 min-w-0">
							<Avatar
								:src="selectedMod.logo?.thumbnailUrl || selectedMod.logo?.url || undefined"
								:alt="selectedMod.name"
								size="44px"
								class="shrink-0"
							/>
							<div class="min-w-0">
								<div class="font-semibold text-sm text-contrast truncate">
									{{ selectedMod.name }}
								</div>
								<div class="text-xs text-secondary truncate">
									ID: {{ selectedMod.id }} · {{ selectedMod.authors.map((a) => a.name).join(', ') }}
								</div>
							</div>
						</div>
						<Button size="sm" type="outlined" :disabled="linking" @click="clearSelectedMod">
							{{ m.changePackBtn }}
						</Button>
					</div>

					<div class="flex flex-col gap-2">
						<div class="text-xs font-semibold uppercase tracking-wide text-secondary">
							{{ m.pickVersionTitle }}
						</div>
						<p class="m-0 text-xs text-secondary">{{ m.pickVersionHint }}</p>

						<div v-if="loadingFiles" class="py-6 flex justify-center">
							<LoadingIndicator />
						</div>
						<div v-else-if="modFiles.length === 0" class="py-4 text-center text-sm text-secondary">
							{{ m.noFilesFound }}
						</div>
						<div v-else class="flex flex-col gap-1.5 max-h-[280px] overflow-y-auto pr-1">
							<button
								v-for="file in modFiles"
								:key="file.id"
								type="button"
								:class="[
									'w-full text-left rounded-xl border border-solid px-3.5 py-2.5 flex items-center justify-between gap-3 cursor-pointer transition-colors',
									selectedFileId === file.id
										? 'border-brand bg-brand-highlight'
										: 'border-surface-4 bg-surface-2 hover:border-surface-5',
								]"
								@click="selectedFileId = file.id"
							>
								<div class="min-w-0 flex-1">
									<div class="flex items-center gap-2">
										<span class="font-medium text-sm text-contrast truncate">
											{{ file.displayName || file.fileName }}
										</span>
										<span
											class="rounded-md px-2 py-0.5 text-[11px] font-semibold shrink-0"
											:class="releaseTypeClass(file.releaseType)"
										>
											{{ releaseTypeLabel(file.releaseType) }}
										</span>
									</div>
									<div class="text-xs text-secondary mt-0.5 flex flex-wrap gap-2">
										<span>{{ formatDate(file.fileDate) }}</span>
										<span v-if="file.gameVersions.length > 0">
											{{ file.gameVersions.slice(0, 5).join(', ') }}
										</span>
									</div>
								</div>
								<CheckCircleIcon
									v-if="selectedFileId === file.id"
									class="size-5 text-brand shrink-0"
									aria-hidden="true"
								/>
							</button>
						</div>
					</div>
				</template>

				<div class="flex items-center justify-end gap-2 pt-2 border-0 border-t border-solid border-surface-4">
					<Button type="outlined" :disabled="linking" @click="hide">
						{{ m.cancelBtn }}
					</Button>
					<Button
						v-if="selectedMod"
						type="colored"
						color="brand"
						:loading="linking"
						:disabled="!selectedFileId"
						@click="confirmLink"
					>
						<LinkIcon class="size-4" aria-hidden="true" />
						{{ m.confirmLinkBtn }}
					</Button>
				</div>
			</template>
		</div>
	</NewModal>
</template>

<script setup lang="ts">
import {
	CheckCircleIcon,
	CurseForgeIcon,
	LinkIcon,
	SearchIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Avatar,
	Button,
	Input,
	LoadingIndicator,
	NewModal,
	injectNotificationManager,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'

import {
	CF_CLASS_MODPACKS,
	type CfFile,
	type CfInstanceLink,
	type CfMod,
	cfGetApiKeyStatus,
	cfGetModFiles,
	cfLinkInstance,
	cfResolveModpackRef,
	cfSearch,
} from '@/helpers/curseforge'
import { toError } from '@/helpers/errors'
import type { GameInstance } from '@/helpers/types'
import i18n from '@/i18n.config'

const props = defineProps<{
	instance: GameInstance
	currentLink?: CfInstanceLink | null
}>()

const emit = defineEmits<{
	linked: [link: CfInstanceLink]
}>()

const router = useRouter()
const queryClient = useQueryClient()
const { addNotification } = injectNotificationManager()

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

const messagesRu = {
	modalHeader: 'Привязать сборку к CurseForge',
	noKeyTitle: 'Требуется API-ключ CurseForge',
	noKeyDesc:
		'Чтобы искать сборки и проверять обновления с CurseForge, сначала подключите свой бесплатный API-ключ.',
	goToSetupBtn: 'Настроить ключ CurseForge',
	errorTitle: 'Не удалось выполнить действие',
	urlSectionTitle: 'По ссылке CurseForge, slug или Project ID',
	urlPlaceholder: 'Например: https://www.curseforge.com/minecraft/modpacks/all-the-mods-10 или 925200',
	resolveBtn: 'Найти',
	searchSectionTitle: 'Или поиск по каталогу сборок CurseForge',
	searchByNamePrefix: 'Искать',
	searchPlaceholder: 'Название сборки на CurseForge...',
	searchBtn: 'Поиск',
	selectPackBtn: 'Выбрать',
	noSearchResults: 'По этому запросу сборки не найдены.',
	changePackBtn: 'Выбрать другую',
	pickVersionTitle: 'Какая версия сборки установлена сейчас?',
	pickVersionHint:
		'Укажите текущую версию — лаунчер сразу покажет доступные обновления выше нее или позволит перейти на любую версию.',
	noFilesFound: 'У этой сборки не найдено файлов.',
	cancelBtn: 'Отмена',
	confirmLinkBtn: 'Привязать сборку',
	linkedNotifTitle: 'Сборка привязана к CurseForge',
	linkedNotifText: 'Теперь вы можете проверять и устанавливать обновления в один клик.',
}

const messagesEn = {
	modalHeader: 'Link Modpack to CurseForge',
	noKeyTitle: 'CurseForge API Key Required',
	noKeyDesc:
		'To look up CurseForge modpacks and check for updates, connect your free CurseForge API key first.',
	goToSetupBtn: 'Set Up CurseForge Key',
	errorTitle: 'Action failed',
	urlSectionTitle: 'By CurseForge URL, slug, or Project ID',
	urlPlaceholder: 'e.g. https://www.curseforge.com/minecraft/modpacks/all-the-mods-10 or 925200',
	resolveBtn: 'Resolve',
	searchSectionTitle: 'Or search CurseForge modpacks',
	searchByNamePrefix: 'Search',
	searchPlaceholder: 'Modpack name on CurseForge...',
	searchBtn: 'Search',
	selectPackBtn: 'Select',
	noSearchResults: 'No modpacks matched your search.',
	changePackBtn: 'Change modpack',
	pickVersionTitle: 'Which version is currently installed?',
	pickVersionHint:
		'Select the currently installed release so the launcher can detect newer versions or switch cleanly.',
	noFilesFound: 'No files found for this modpack.',
	cancelBtn: 'Cancel',
	confirmLinkBtn: 'Link Modpack',
	linkedNotifTitle: 'Linked to CurseForge',
	linkedNotifText: 'You can now check for and install modpack updates in one click.',
}

const m = computed(() => (isRu.value ? messagesRu : messagesEn))

const modalRef = ref<InstanceType<typeof NewModal> | null>(null)
const checkingKey = ref(false)
const keyConfigured = ref(false)
const errorMessage = ref<string | null>(null)

const refInput = ref('')
const resolvingRef = ref(false)

const searchInput = ref('')
const searching = ref(false)
const hasSearched = ref(false)
const searchResults = ref<CfMod[]>([])

const selectedMod = ref<CfMod | null>(null)
const modFiles = ref<CfFile[]>([])
const loadingFiles = ref(false)
const selectedFileId = ref<number | null>(null)
const linking = ref(false)
let searchRequestId = 0
let filesRequestId = 0

function resetTransientState() {
	errorMessage.value = null
}

async function show() {
	searchRequestId += 1
	filesRequestId += 1
	errorMessage.value = null
	selectedMod.value = null
	modFiles.value = []
	selectedFileId.value = null
	searchResults.value = []
	hasSearched.value = false
	refInput.value = props.currentLink?.websiteUrl ?? (props.currentLink ? String(props.currentLink.modId) : '')
	searchInput.value = props.instance.name
	modalRef.value?.show()

	checkingKey.value = true
	try {
		const status = await cfGetApiKeyStatus()
		keyConfigured.value = status.configured
	} catch (error) {
		keyConfigured.value = false
		errorMessage.value = toError(error).message
	} finally {
		checkingKey.value = false
	}
}

function hide() {
	modalRef.value?.hide()
}

function goToCurseForgeSetup() {
	hide()
	void router.push('/curseforge')
}

async function handleResolveRef() {
	const raw = refInput.value.trim()
	if (!raw) return
	errorMessage.value = null
	resolvingRef.value = true
	try {
		const resolved = await cfResolveModpackRef(raw)
		await selectModpack(resolved.modInfo, resolved.suggestedFileId ?? null)
	} catch (error) {
		errorMessage.value = toError(error).message
	} finally {
		resolvingRef.value = false
	}
}

async function handleSearch() {
	const q = searchInput.value.trim()
	if (!q) return
	const reqId = ++searchRequestId
	errorMessage.value = null
	searching.value = true
	hasSearched.value = true
	try {
		const resp = await cfSearch({
			classId: CF_CLASS_MODPACKS,
			query: q,
			sortField: 2,
			sortOrder: 'desc',
			pageSize: 12,
		})
		if (reqId !== searchRequestId) return
		searchResults.value = resp.data
	} catch (error) {
		if (reqId !== searchRequestId) return
		errorMessage.value = toError(error).message
	} finally {
		if (reqId === searchRequestId) {
			searching.value = false
		}
	}
}

function searchByInstanceName() {
	searchInput.value = props.instance.name
	void handleSearch()
}

async function selectModpack(mod: CfMod, preferredFileId: number | null = null) {
	const reqId = ++filesRequestId
	selectedMod.value = mod
	modFiles.value = []
	selectedFileId.value = null
	loadingFiles.value = true
	errorMessage.value = null

	try {
		const resp = await cfGetModFiles({
			modId: mod.id,
			pageSize: 50,
		})
		if (reqId !== filesRequestId || selectedMod.value?.id !== mod.id) return
		const files = [...resp.data].sort(
			(a, b) => Date.parse(b.fileDate) - Date.parse(a.fileDate) || b.id - a.id,
		)
		modFiles.value = files

		if (preferredFileId && files.some((f) => f.id === preferredFileId)) {
			selectedFileId.value = preferredFileId
		} else if (
			props.currentLink?.modId === mod.id &&
			files.some((f) => f.id === props.currentLink?.fileId)
		) {
			selectedFileId.value = props.currentLink.fileId
		} else {
			const matchingGameVer = files.find((f) =>
				f.gameVersions.includes(props.instance.game_version),
			)
			selectedFileId.value = matchingGameVer?.id ?? files[0]?.id ?? null
		}
	} catch (error) {
		if (reqId !== filesRequestId || selectedMod.value?.id !== mod.id) return
		errorMessage.value = toError(error).message
	} finally {
		if (reqId === filesRequestId) {
			loadingFiles.value = false
		}
	}
}

function clearSelectedMod() {
	filesRequestId += 1
	selectedMod.value = null
	modFiles.value = []
	selectedFileId.value = null
	loadingFiles.value = false
	errorMessage.value = null
}

async function confirmLink() {
	if (!selectedMod.value || !selectedFileId.value) return
	errorMessage.value = null
	linking.value = true
	try {
		const link = await cfLinkInstance(
			props.instance.id,
			selectedMod.value.id,
			selectedFileId.value,
		)
		await Promise.all([
			queryClient.invalidateQueries({ queryKey: ['cf-instance-link', props.instance.id] }),
			queryClient.invalidateQueries({ queryKey: ['cf-modpack-update', props.instance.id] }),
		])
		addNotification({
			title: m.value.linkedNotifTitle,
			text: `${link.modName} — ${link.fileDisplayName || link.fileName}. ${m.value.linkedNotifText}`,
			type: 'success',
		})
		emit('linked', link)
		hide()
	} catch (error) {
		errorMessage.value = toError(error).message
	} finally {
		linking.value = false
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

function formatDownloads(count: number): string {
	if (count >= 1_000_000) return `${(count / 1_000_000).toFixed(1)}M`
	if (count >= 1_000) return `${(count / 1_000).toFixed(1)}K`
	return String(count)
}

defineExpose({ show, hide })
</script>
