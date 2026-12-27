<template>
	<div
		v-if="!hideWhenModrinthLinked"
		class="border-0 border-t border-solid border-surface-5 pt-6 flex flex-col gap-3"
	>
		<div class="flex flex-wrap items-start justify-between gap-4">
			<div class="flex min-w-0 flex-col gap-1">
				<div class="flex items-center gap-2">
					<CurseForgeIcon class="size-4 text-brand shrink-0" aria-hidden="true" />
					<h3 class="m-0 text-base font-semibold text-contrast">{{ m.title }}</h3>
				</div>
				<p class="m-0 text-sm text-secondary">{{ m.description }}</p>
			</div>
		</div>

		<div
			v-if="link"
			class="rounded-xl border border-solid border-surface-4 bg-surface-2 px-4 py-3 flex flex-wrap items-center justify-between gap-3"
		>
			<div class="flex items-center gap-3 min-w-0 flex-1">
				<Avatar
					v-if="link.logoUrl"
					:src="link.logoUrl"
					:alt="link.modName"
					size="40px"
					class="shrink-0"
				/>
				<CurseForgeIcon v-else class="size-6 text-brand shrink-0" aria-hidden="true" />
				<div class="min-w-0">
					<div class="font-semibold text-sm text-contrast truncate">{{ link.modName }}</div>
					<div class="text-xs text-secondary truncate">
						{{ m.currentVersionLabel }}: {{ link.fileDisplayName || link.fileName }}
					</div>
				</div>
			</div>

			<div class="flex flex-wrap items-center gap-2 shrink-0">
				<Button
					v-if="link.websiteUrl"
					size="sm"
					type="outlined"
					@click="openExternalPage(link.websiteUrl)"
				>
					<ExternalIcon class="size-4" aria-hidden="true" />
					CurseForge
				</Button>
				<Button
					size="sm"
					type="outlined"
					:disabled="disabled || unlinking"
					@click="linkModalRef?.show()"
				>
					<LinkIcon class="size-4" aria-hidden="true" />
					{{ m.changeBtn }}
				</Button>
				<Button
					size="sm"
					type="outlined"
					color="red"
					:loading="unlinking"
					:disabled="disabled"
					@click="handleUnlink"
				>
					<UnlinkIcon class="size-4" aria-hidden="true" />
					{{ m.unlinkBtn }}
				</Button>
			</div>
		</div>

		<div v-else class="flex items-center gap-2">
			<Button
				size="sm"
				type="outlined"
				:disabled="disabled || linkQuery.isLoading.value"
				@click="linkModalRef?.show()"
			>
				<LinkIcon class="size-4" aria-hidden="true" />
				{{ m.linkBtn }}
			</Button>
		</div>

		<CurseForgeLinkModal
			ref="linkModalRef"
			:instance="instance"
			:current-link="link"
		/>
	</div>
</template>

<script setup lang="ts">
import {
	CurseForgeIcon,
	ExternalIcon,
	LinkIcon,
	UnlinkIcon,
} from '@modrinth/assets'
import { Avatar, Button, injectNotificationManager } from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, ref } from 'vue'

import { cfGetInstanceLink, cfUnlinkInstance } from '@/helpers/curseforge'
import { toError } from '@/helpers/errors'
import type { GameInstance } from '@/helpers/types'
import i18n from '@/i18n.config'

import CurseForgeLinkModal from './CurseForgeLinkModal.vue'

const props = defineProps<{
	instance: GameInstance
	isModrinthLinked?: boolean
	disabled?: boolean
}>()

const queryClient = useQueryClient()
const { addNotification, handleError } = injectNotificationManager()

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

const messagesRu = {
	title: 'Привязка к CurseForge',
	description:
		'Привяжите инстанс к сборке на CurseForge, чтобы проверять и устанавливать обновления в один клик с сохранением миров и настроек.',
	currentVersionLabel: 'Текущая версия',
	linkBtn: 'Привязать к CurseForge',
	changeBtn: 'Сменить сборку',
	unlinkBtn: 'Отвязать',
	unlinkedTitle: 'Привязка CurseForge удалена',
	unlinkedText: 'Инстанс больше не отслеживает обновления сборки с CurseForge.',
}

const messagesEn = {
	title: 'CurseForge Modpack Link',
	description:
		'Link this instance to a CurseForge modpack to check for and install updates in one click while keeping your worlds and settings.',
	currentVersionLabel: 'Current version',
	linkBtn: 'Link to CurseForge',
	changeBtn: 'Change modpack',
	unlinkBtn: 'Unlink',
	unlinkedTitle: 'CurseForge link removed',
	unlinkedText: 'This instance is no longer linked to a CurseForge modpack.',
}

const m = computed(() => (isRu.value ? messagesRu : messagesEn))

const linkModalRef = ref<InstanceType<typeof CurseForgeLinkModal> | null>(null)
const unlinking = ref(false)

const linkQuery = useQuery({
	queryKey: computed(() => ['cf-instance-link', props.instance.id]),
	queryFn: () => cfGetInstanceLink(props.instance.id),
	enabled: computed(() => !!props.instance.id),
	networkMode: 'always',
})

const link = computed(() => linkQuery.data.value ?? null)
const hideWhenModrinthLinked = computed(() => !!props.isModrinthLinked && !link.value)

function openExternalPage(url?: string | null) {
	if (!url) return
	void openUrl(url)
}

async function handleUnlink() {
	unlinking.value = true
	try {
		await cfUnlinkInstance(props.instance.id)
		await Promise.all([
			queryClient.invalidateQueries({ queryKey: ['cf-instance-link', props.instance.id] }),
			queryClient.invalidateQueries({ queryKey: ['cf-modpack-update', props.instance.id] }),
		])
		addNotification({
			title: m.value.unlinkedTitle,
			text: m.value.unlinkedText,
			type: 'info',
		})
	} catch (error) {
		handleError(toError(error))
	} finally {
		unlinking.value = false
	}
}
</script>
