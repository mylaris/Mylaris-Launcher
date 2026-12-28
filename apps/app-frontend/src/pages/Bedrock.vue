<script setup lang="ts">
import {
	CubeIcon,
	ExternalIcon,
	FolderOpenIcon,
	MoreVerticalIcon,
	PlayIcon,
	RefreshCwIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	type ButtonMenuOption,
	IconButton,
	injectNotificationManager,
	PageHeader,
	PageHeaderActions,
	TeleportOverflowMenu,
} from '@modrinth/ui'
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'

import {
	type BedrockEdition,
	type BedrockInstallation,
	type BedrockStatus,
	bedrockGetStatus,
	bedrockLaunch,
	bedrockOpenDataDir,
	bedrockOpenStore,
} from '@/helpers/bedrock'
import i18n from '@/i18n.config'
import { useRootBreadcrumb } from '@/shared/breadcrumbs'

const POLL_INTERVAL_MS = 5000

const { addNotification } = injectNotificationManager()
const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

useRootBreadcrumb({
	slot: 'root',
	id: 'bedrock',
	label: 'Bedrock Edition',
	to: '/bedrock',
	visual: { type: 'icon', component: CubeIcon },
})

const copy = computed(() =>
	isRu.value
		? {
				title: 'Minecraft: Bedrock Edition',
				subtitle:
					'Обнаружение и запуск официальных версий для Windows (Microsoft Store и Xbox App).',
				refresh: 'Обновить',
				unsupportedTitle: 'Доступно только на Windows',
				unsupportedText:
					'Запуск официального Minecraft: Bedrock Edition поддерживается только в Windows 10/11.',
				loadErrorTitle: 'Не удалось проверить Bedrock',
				launchErrorTitle: 'Ошибка запуска Bedrock',
				openDirErrorTitle: 'Не удалось открыть папку данных',
				openStoreErrorTitle: 'Не удалось открыть Microsoft Store',
				launchedTitle: 'Запуск Minecraft: Bedrock Edition',
				launchedText: (name: string) => `Отправлен запрос на запуск ${name}.`,
				releaseName: 'Minecraft: Bedrock Edition',
				releaseDesc: 'Основной стабильный клиент для Windows (UWP / GDK).',
				previewName: 'Minecraft Preview',
				previewDesc: 'Тестовая версия с ранним доступом к новым функциям.',
				statusRunning: 'Запущено',
				statusInstalled: 'Установлено',
				statusNotInstalled: 'Не установлено',
				versionLabel: 'Версия',
				dataDirLabel: 'Папка данных',
				dataDirMissing: 'Будет создана после первого запуска игры.',
				packageLabel: 'Пакет',
				play: 'Играть',
				launching: 'Запуск...',
				running: 'Запущено',
				openDataDir: 'Папка данных',
				openStore: 'Открыть в Microsoft Store',
				notInstalledHint: 'После установки нажмите «Обновить», чтобы клиент появился здесь.',
				loading: 'Проверка установленных версий...',
				infoTitle: 'Как это работает',
				infoText:
					'Mylaris Launcher запускает официальную копию Minecraft: Bedrock Edition, установленную через Microsoft Store или Xbox App. Авторизация и лицензия используются из вашего аккаунта Microsoft / Xbox внутри самой игры.',
			}
		: {
				title: 'Minecraft: Bedrock Edition',
				subtitle:
					'Detect and launch official Windows installations from the Microsoft Store and Xbox App.',
				refresh: 'Refresh',
				unsupportedTitle: 'Windows only',
				unsupportedText:
					'Launching official Minecraft: Bedrock Edition is only supported on Windows 10/11.',
				loadErrorTitle: 'Failed to detect Bedrock',
				launchErrorTitle: 'Failed to launch Bedrock',
				openDirErrorTitle: 'Failed to open data folder',
				openStoreErrorTitle: 'Failed to open Microsoft Store',
				launchedTitle: 'Launching Minecraft: Bedrock Edition',
				launchedText: (name: string) => `Launch request sent for ${name}.`,
				releaseName: 'Minecraft: Bedrock Edition',
				releaseDesc: 'Main stable Windows client (UWP / GDK).',
				previewName: 'Minecraft Preview',
				previewDesc: 'Preview build with early access to upcoming features.',
				statusRunning: 'Running',
				statusInstalled: 'Installed',
				statusNotInstalled: 'Not installed',
				versionLabel: 'Version',
				dataDirLabel: 'Data folder',
				dataDirMissing: 'Will be created after launching the game once.',
				packageLabel: 'Package',
				play: 'Play',
				launching: 'Launching...',
				running: 'Running',
				openDataDir: 'Data folder',
				openStore: 'Open in Microsoft Store',
				notInstalledHint: 'After installing, click Refresh so the client appears here.',
				loading: 'Checking installed editions...',
				infoTitle: 'How it works',
				infoText:
					'Mylaris Launcher launches your official Minecraft: Bedrock Edition installed via the Microsoft Store or Xbox App. Sign-in and ownership are handled by your Microsoft / Xbox account inside the game.',
			},
)

const status = ref<BedrockStatus | null>(null)
const isLoading = ref(true)
const isRefreshing = ref(false)
const launchingEdition = ref<BedrockEdition | null>(null)
const openingDirEdition = ref<BedrockEdition | null>(null)
const openingStoreEdition = ref<BedrockEdition | null>(null)
const loadError = ref<string | null>(null)

let pollTimer: ReturnType<typeof setInterval> | null = null
let isDisposed = false

function extractErrorMessage(err: unknown): string {
	if (err && typeof err === 'object' && 'message' in err && typeof err.message === 'string') {
		return err.message
	}
	if (err instanceof Error) return err.message
	return String(err)
}

function getEditionName(edition: BedrockEdition): string {
	return edition === 'release' ? copy.value.releaseName : copy.value.previewName
}

function getEditionDesc(edition: BedrockEdition): string {
	return edition === 'release' ? copy.value.releaseDesc : copy.value.previewDesc
}

function getStatusLabel(item: BedrockInstallation): string {
	if (item.isRunning) return copy.value.statusRunning
	if (item.installed) return copy.value.statusInstalled
	return copy.value.statusNotInstalled
}

function getStatusClasses(item: BedrockInstallation): string {
	if (item.isRunning) {
		return 'bg-green/15 text-green'
	}
	if (item.installed) {
		return 'bg-brand-highlight text-brand'
	}
	return 'bg-surface-4 text-secondary'
}

function getCardMenuOptions(item: BedrockInstallation): ButtonMenuOption[] {
	const options: ButtonMenuOption[] = [
		{
			id: 'open-data-dir',
			label: copy.value.openDataDir,
			icon: FolderOpenIcon,
			disabled: !item.dataDirExists || !status.value?.supported || openingDirEdition.value === item.edition,
			action: () => void handleOpenDataDir(item),
		},
		{
			id: 'open-store',
			label: copy.value.openStore,
			icon: ExternalIcon,
			disabled: !status.value?.supported || openingStoreEdition.value === item.edition,
			action: () => void handleOpenStore(item),
		},
	]
	return options
}

async function fetchStatus(manual = false) {
	if (manual) {
		isRefreshing.value = true
	}
	try {
		const next = await bedrockGetStatus()
		if (isDisposed) return
		status.value = next
		loadError.value = null
	} catch (err) {
		if (isDisposed) return
		const message = extractErrorMessage(err)
		loadError.value = message
		if (manual) {
			addNotification({
				title: copy.value.loadErrorTitle,
				text: message,
				type: 'error',
			})
		}
	} finally {
		if (!isDisposed) {
			isLoading.value = false
			isRefreshing.value = false
		}
	}
}

async function handleLaunch(item: BedrockInstallation) {
	if (!item.installed || item.isRunning || launchingEdition.value) return
	launchingEdition.value = item.edition
	try {
		await bedrockLaunch(item.edition)
		addNotification({
			title: copy.value.launchedTitle,
			text: copy.value.launchedText(getEditionName(item.edition)),
			type: 'success',
		})
		setTimeout(() => {
			if (!isDisposed) {
				void fetchStatus(false)
			}
		}, 1500)
	} catch (err) {
		addNotification({
			title: copy.value.launchErrorTitle,
			text: extractErrorMessage(err),
			type: 'error',
		})
	} finally {
		launchingEdition.value = null
	}
}

async function handleOpenDataDir(item: BedrockInstallation) {
	if (!item.dataDirExists || openingDirEdition.value) return
	openingDirEdition.value = item.edition
	try {
		await bedrockOpenDataDir(item.edition)
	} catch (err) {
		addNotification({
			title: copy.value.openDirErrorTitle,
			text: extractErrorMessage(err),
			type: 'error',
		})
	} finally {
		openingDirEdition.value = null
	}
}

async function handleOpenStore(item: BedrockInstallation) {
	if (openingStoreEdition.value) return
	openingStoreEdition.value = item.edition
	try {
		await bedrockOpenStore(item.edition)
	} catch (err) {
		addNotification({
			title: copy.value.openStoreErrorTitle,
			text: extractErrorMessage(err),
			type: 'error',
		})
	} finally {
		openingStoreEdition.value = null
	}
}

onMounted(() => {
	void fetchStatus(false)
	pollTimer = setInterval(() => {
		if (!document.hidden) {
			void fetchStatus(false)
		}
	}, POLL_INTERVAL_MS)
})

onBeforeUnmount(() => {
	isDisposed = true
	if (pollTimer) {
		clearInterval(pollTimer)
		pollTimer = null
	}
})
</script>

<template>
	<div class="p-6 max-w-5xl mx-auto flex flex-col gap-6">
		<PageHeader :title="copy.title" :summary="copy.subtitle">
			<template #leading>
				<div
					class="flex items-center justify-center size-12 rounded-xl bg-surface-4 text-contrast shrink-0"
				>
					<CubeIcon class="size-6" aria-hidden="true" />
				</div>
			</template>

			<template #actions>
				<PageHeaderActions>
					<IconButton
						v-tooltip="copy.refresh"
						type="quiet"
						size="lg"
						:label="copy.refresh"
						:disabled="isLoading || isRefreshing"
						@click="fetchStatus(true)"
					>
						<RefreshCwIcon
							:class="isRefreshing ? 'animate-spin' : ''"
							aria-hidden="true"
						/>
					</IconButton>
				</PageHeaderActions>
			</template>
		</PageHeader>

		<Admonition v-if="loadError" type="critical" :header="copy.loadErrorTitle">
			{{ loadError }}
		</Admonition>

		<Admonition
			v-else-if="status && !status.supported"
			type="warning"
			:header="copy.unsupportedTitle"
		>
			{{ copy.unsupportedText }}
		</Admonition>

		<div v-if="isLoading" class="grid grid-cols-1 lg:grid-cols-2 gap-4">
			<div
				v-for="idx in 2"
				:key="idx"
				class="rounded-2xl bg-bg-raised border border-solid border-surface-5 p-5 flex flex-col gap-4 animate-pulse"
			>
				<div class="h-6 w-48 rounded-lg bg-surface-4" />
				<div class="h-4 w-72 rounded-lg bg-surface-4" />
				<div class="h-9 w-32 rounded-lg bg-surface-4" />
			</div>
		</div>

		<div v-else-if="status" class="grid grid-cols-1 lg:grid-cols-2 gap-4">
			<div
				v-for="item in status.installations"
				:key="item.edition"
				class="rounded-2xl bg-bg-raised border border-solid border-surface-5 p-5 flex flex-col justify-between gap-5"
			>
				<div class="flex flex-col gap-3">
					<div class="flex items-start justify-between gap-3">
						<div class="min-w-0">
							<h2 class="m-0 text-lg font-semibold text-contrast leading-snug">
								{{ getEditionName(item.edition) }}
							</h2>
							<p class="m-0 mt-1 text-sm text-secondary">
								{{ getEditionDesc(item.edition) }}
							</p>
						</div>

						<span
							class="inline-flex items-center px-2.5 py-1 rounded-full text-xs font-medium whitespace-nowrap shrink-0"
							:class="getStatusClasses(item)"
						>
							{{ getStatusLabel(item) }}
						</span>
					</div>

					<div
						v-if="item.installed && item.version"
						class="text-xs text-secondary flex items-center gap-1.5"
					>
						<span>{{ copy.versionLabel }}:</span>
						<span class="font-medium text-contrast">v{{ item.version }}</span>
					</div>
				</div>

				<div class="flex flex-col gap-2">
					<div v-if="item.installed" class="flex items-center gap-2">
						<Button
							type="colored"
							color="brand"
							:loading="launchingEdition === item.edition"
							:disabled="
								item.isRunning ||
								!status.supported ||
								(launchingEdition !== null && launchingEdition !== item.edition)
							"
							@click="handleLaunch(item)"
						>
							<PlayIcon class="size-4" aria-hidden="true" />
							<span v-if="launchingEdition === item.edition">{{ copy.launching }}</span>
							<span v-else-if="item.isRunning">{{ copy.running }}</span>
							<span v-else>{{ copy.play }}</span>
						</Button>

						<IconButton
							v-tooltip="copy.openDataDir"
							type="quiet"
							:label="copy.openDataDir"
							:disabled="!item.dataDirExists || !status.supported || openingDirEdition === item.edition"
							@click="handleOpenDataDir(item)"
						>
							<FolderOpenIcon aria-hidden="true" />
						</IconButton>

						<TeleportOverflowMenu
							type="quiet"
							:label="isRu ? 'Дополнительные действия' : 'More actions'"
							:tooltip="isRu ? 'Дополнительные действия' : 'More actions'"
							:options="getCardMenuOptions(item)"
						>
							<MoreVerticalIcon />
						</TeleportOverflowMenu>
					</div>

					<template v-else>
						<div class="flex items-center gap-2">
							<Button
								type="outlined"
								:loading="openingStoreEdition === item.edition"
								:disabled="!status.supported"
								@click="handleOpenStore(item)"
							>
								<ExternalIcon class="size-4" aria-hidden="true" />
								{{ copy.openStore }}
							</Button>
						</div>
						<p v-if="status.supported" class="m-0 text-xs text-secondary">
							{{ copy.notInstalledHint }}
						</p>
					</template>
				</div>
			</div>
		</div>

		<Admonition type="info" :header="copy.infoTitle">
			{{ copy.infoText }}
		</Admonition>
	</div>
</template>
