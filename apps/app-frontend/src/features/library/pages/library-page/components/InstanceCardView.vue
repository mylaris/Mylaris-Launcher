<script setup lang="ts">
import { Avatar, truncatedTooltip } from '@modrinth/ui'
import { computed, ref } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings.ts'
import { useImageThumbnail } from '@/composables/use-image-thumbnail'
import { useLibraryCustomization } from '@/composables/use-library-customization'
import type { LibraryInstance } from '@/features/library/library-instance'
import { getInstanceIconUrl } from '@/helpers/instance'

const props = withDefaults(
	defineProps<{
		instance: LibraryInstance
		selected?: boolean
		dimmed?: boolean
	}>(),
	{
		selected: false,
		dimmed: false,
	},
)

const localIcon = computed(() => {
	const path = props.instance.icon_path
	return path && !/^https?:/.test(path) && !path.toLowerCase().endsWith('.svg') ? path : undefined
})
const appSettings = useAppSettings()
const customization = useLibraryCustomization()
const compactMode = computed(() => appSettings.compactInstanceCards)
const isWideMode = computed(() => !compactMode.value && customization.wideCoverCards)
const coverUrl = computed(() => customization.getCoverUrl(props.instance.id))
const instanceTags = computed(() => customization.getInstanceTags(props.instance.id))
const visibleTags = computed(() => instanceTags.value.slice(0, 3))
const overflowTagCount = computed(() => Math.max(0, instanceTags.value.length - 3))
const thumbnail = useImageThumbnail(
	localIcon,
	() => (compactMode.value ? 96 : 384),
	() => ('modified' in props.instance ? String(props.instance.modified) : ''),
)
const iconSrc = computed(() =>
	localIcon.value ? thumbnail.value : getInstanceIconUrl(props.instance.icon_path),
)

function tagPillStyle(color: string) {
	return {
		backgroundColor: `${color}22`,
		borderColor: `${color}66`,
		color: 'var(--color-contrast)',
	}
}

const nameRef = ref<HTMLElement | null>(null)
const versionRef = ref<HTMLElement | null>(null)
</script>

<template>
	<div
		class="card-surface relative flex w-full min-w-0 select-none overflow-clip text-left transition-[background-color,border-color,filter]"
		:class="{
			'flex-row items-center justify-start gap-2.5 rounded-xl p-2.5': compactMode,
			'flex-col items-start justify-end gap-3 rounded-[20px] p-3': !compactMode,
			'[border-color:color-mix(in_srgb,var(--color-text-primary)_40%,transparent)] brightness-110':
				selected,
		}"
	>
		<div
			class="relative flex shrink-0 items-center justify-center max-w-full overflow-clip"
			:class="[
				compactMode
					? 'size-10 rounded-lg'
					: isWideMode
						? 'aspect-[16/9] min-w-full rounded-2xl bg-surface-1'
						: 'aspect-square min-w-full rounded-2xl',
				{ 'bg-surface-1': dimmed },
			]"
		>
			<template v-if="coverUrl">
				<img
					:src="coverUrl"
					class="pointer-events-none h-full w-full object-cover"
					:class="{ 'opacity-25': dimmed }"
					loading="lazy"
					alt=""
				/>
				<div
					v-if="!compactMode"
					class="pointer-events-none absolute inset-x-0 bottom-0 h-1/2 bg-gradient-to-t from-black/55 to-transparent"
				/>
				<Avatar
					v-if="!compactMode"
					class="pointer-events-none absolute left-2 top-2 !rounded-lg ring-1 ring-white/25"
					size="32px"
					:src="iconSrc"
					cache-icon
					loading="lazy"
					:tint-by="instance.id"
					alt=""
					no-shadow
					pad-transparent-corners
				/>
			</template>
			<template v-else-if="isWideMode">
				<Avatar
					class="pointer-events-none absolute inset-0 scale-125 opacity-35 blur-md"
					size="100%"
					:src="iconSrc"
					cache-icon
					loading="lazy"
					:tint-by="instance.id"
					alt=""
					no-shadow
				/>
				<Avatar
					class="pointer-events-none relative z-[1] !rounded-xl"
					:class="{ 'opacity-25': dimmed }"
					size="56px"
					:src="iconSrc"
					cache-icon
					loading="lazy"
					:tint-by="instance.id"
					alt=""
					no-shadow
					pad-transparent-corners
				/>
			</template>
			<Avatar
				v-else
				class="pointer-events-none outline-none"
				:class="[compactMode ? '!rounded-lg' : '!rounded-2xl', { 'opacity-25': dimmed }]"
				size="100%"
				:src="iconSrc"
				cache-icon
				loading="lazy"
				:tint-by="instance.id"
				alt=""
				no-shadow
				pad-transparent-corners
			/>
			<slot name="icon-overlay" :compact="compactMode" />
			<slot name="loading" :compact="compactMode" />
			<div
				class="absolute z-[1] flex items-center justify-center"
				:class="compactMode ? 'inset-0' : 'bottom-1.5 right-1.5 size-12'"
			>
				<slot name="leading" :compact="compactMode" />
			</div>
		</div>
		<div
			class="flex min-w-0 w-full flex-col items-start justify-center gap-1 px-0.5"
			:class="{ 'pr-10': compactMode }"
		>
			<p
				ref="nameRef"
				v-tooltip="truncatedTooltip(nameRef, instance.name)"
				class="m-0 w-full truncate text-base font-semibold leading-5 text-contrast"
			>
				{{ instance.name }}
			</p>
			<p
				ref="versionRef"
				v-tooltip="truncatedTooltip(versionRef, `${instance.loader} ${instance.game_version}`)"
				class="m-0 w-full truncate text-sm font-medium capitalize leading-[18px] text-primary"
			>
				{{ instance.loader }} {{ instance.game_version }}
			</p>
			<div
				v-if="!compactMode && instanceTags.length > 0"
				class="mt-0.5 flex w-full flex-nowrap items-center gap-1 overflow-hidden"
			>
				<span
					v-for="tag in visibleTags"
					:key="tag.id"
					class="inline-flex min-w-0 max-w-full items-center gap-1 truncate rounded-md border border-solid px-1.5 py-0.5 text-[11px] font-medium leading-tight"
					:style="tagPillStyle(tag.color)"
				>
					<span
						class="size-1.5 shrink-0 rounded-full"
						:style="{ backgroundColor: tag.color }"
					/>
					<span class="truncate">{{ tag.label }}</span>
				</span>
				<span
					v-if="overflowTagCount > 0"
					class="shrink-0 rounded-md bg-surface-4 px-1.5 py-0.5 text-[11px] font-medium text-secondary"
				>
					+{{ overflowTagCount }}
				</span>
			</div>
		</div>
		<slot name="overlay" :compact="compactMode" />
	</div>
</template>
