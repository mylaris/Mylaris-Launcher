<script setup lang="ts">
import { CheckIcon, ImageIcon, PlusIcon, TrashIcon, UploadIcon } from '@modrinth/assets'
import { Button, injectNotificationManager, Input, NewModal } from '@modrinth/ui'
import { open } from '@tauri-apps/plugin-dialog'
import { computed, ref, watch } from 'vue'

import {
	TAG_COLOR_PRESETS,
	useLibraryCustomization,
} from '@/composables/use-library-customization'
import i18n from '@/i18n.config'

const customization = useLibraryCustomization()
const { addNotification } = injectNotificationManager()

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))

const modalRef = ref<InstanceType<typeof NewModal> | null>(null)
const newTagLabel = ref('')
const newTagColor = ref<string>(TAG_COLOR_PRESETS[0])
const busyCover = ref(false)

const target = computed(() => customization.editorTarget)
const coverUrl = computed(() =>
	target.value ? customization.getCoverUrl(target.value.instanceId) : null,
)
const assignedTagIds = computed(() => {
	if (!target.value) return new Set<string>()
	return new Set(customization.getInstanceTags(target.value.instanceId).map((t) => t.id))
})

watch(target, (next) => {
	if (next) {
		modalRef.value?.show()
	} else {
		modalRef.value?.hide()
	}
})

function handleClose() {
	customization.closeCustomizeModal()
}

async function handlePickCover() {
	if (!target.value || busyCover.value) return
	busyCover.value = true
	try {
		const selected = await open({
			multiple: false,
			directory: false,
			filters: [
				{
					name: 'Cover Images',
					extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'],
				},
			],
		})
		if (!selected || Array.isArray(selected)) return
		await customization.setCover(target.value.instanceId, selected)
		addNotification({
			title: isRu.value ? 'Обложка обновлена' : 'Cover updated',
			text: target.value.instanceName,
			type: 'success',
		})
	} catch (error) {
		addNotification({
			title: isRu.value ? 'Не удалось загрузить обложку' : 'Failed to set cover',
			text: error instanceof Error ? error.message : String(error),
			type: 'error',
		})
	} finally {
		busyCover.value = false
	}
}

async function handleRemoveCover() {
	if (!target.value || busyCover.value) return
	busyCover.value = true
	try {
		await customization.clearCover(target.value.instanceId)
		addNotification({
			title: isRu.value ? 'Обложка удалена' : 'Cover removed',
			text: target.value.instanceName,
			type: 'success',
		})
	} catch (error) {
		addNotification({
			title: isRu.value ? 'Не удалось удалить обложку' : 'Failed to remove cover',
			text: error instanceof Error ? error.message : String(error),
			type: 'error',
		})
	} finally {
		busyCover.value = false
	}
}

function handleCreateTag() {
	const label = newTagLabel.value.trim()
	if (!label) return
	const created = customization.createTag(label, newTagColor.value)
	if (target.value) {
		customization.toggleInstanceTag(target.value.instanceId, created.id)
	}
	newTagLabel.value = ''
}
</script>

<template>
	<NewModal
		ref="modalRef"
		:header="
			target
				? isRu
					? `Обложка и теги: ${target.instanceName}`
					: `Cover & Tags: ${target.instanceName}`
				: isRu
					? 'Обложка и теги'
					: 'Cover & Tags'
		"
		max-width="540px"
		@on-hide="handleClose"
	>
		<div v-if="target" class="flex flex-col gap-5">
			<!-- Cover Banner Section -->
			<section class="flex flex-col gap-3">
				<div class="flex items-center justify-between gap-2">
					<h3 class="m-0 flex items-center gap-2 text-sm font-semibold text-contrast">
						<ImageIcon class="size-4 text-brand" aria-hidden="true" />
						{{ isRu ? 'Баннер / обложка (16:9)' : 'Cover Banner (16:9)' }}
					</h3>
				</div>

				<div
					class="relative flex aspect-[16/9] w-full items-center justify-center overflow-hidden rounded-xl border border-solid border-surface-4 bg-surface-2"
				>
					<img
						v-if="coverUrl"
						:src="coverUrl"
						class="h-full w-full object-cover"
						:alt="target.instanceName"
					/>
					<div v-else class="flex flex-col items-center gap-2 text-xs text-secondary">
						<ImageIcon class="size-8 opacity-50" aria-hidden="true" />
						<span>
							{{ isRu ? 'Обложка не установлена' : 'No custom cover set' }}
						</span>
					</div>
				</div>

				<div class="flex flex-wrap items-center gap-2">
					<Button
						size="sm"
						type="colored"
						color="brand"
						:loading="busyCover"
						@click="handlePickCover"
					>
						<UploadIcon class="size-4" aria-hidden="true" />
						{{ isRu ? 'Выбрать обложку...' : 'Choose Cover...' }}
					</Button>
					<Button
						v-if="coverUrl"
						size="sm"
						type="outlined"
						color="red"
						:disabled="busyCover"
						@click="handleRemoveCover"
					>
						<TrashIcon class="size-4" aria-hidden="true" />
						{{ isRu ? 'Удалить обложку' : 'Remove Cover' }}
					</Button>
				</div>
			</section>

			<!-- Color Tags Section -->
			<section class="flex flex-col gap-3 border-0 border-t border-solid border-divider pt-4">
				<h3 class="m-0 text-sm font-semibold text-contrast">
					{{ isRu ? 'Цветные теги' : 'Color Tags' }}
				</h3>

				<div v-if="customization.tags.length > 0" class="flex flex-wrap gap-2">
					<div
						v-for="tag in customization.tags"
						:key="tag.id"
						class="inline-flex items-center gap-1 rounded-lg border border-solid px-2 py-1 text-xs font-medium transition-colors"
						:style="{
							backgroundColor: assignedTagIds.has(tag.id) ? `${tag.color}30` : 'var(--surface-3)',
							borderColor: assignedTagIds.has(tag.id) ? tag.color : 'var(--surface-4)',
							color: 'var(--color-contrast)',
						}"
					>
						<button
							type="button"
							class="inline-flex items-center gap-1.5 border-0 bg-transparent p-0 text-xs font-medium text-inherit cursor-pointer"
							@click="customization.toggleInstanceTag(target.instanceId, tag.id)"
						>
							<span
								class="size-2.5 rounded-full"
								:style="{ backgroundColor: tag.color }"
							/>
							<span>{{ tag.label }}</span>
							<CheckIcon v-if="assignedTagIds.has(tag.id)" class="size-3.5" aria-hidden="true" />
						</button>
						<button
							type="button"
							class="ml-0.5 inline-flex items-center border-0 bg-transparent p-0.5 text-secondary hover:text-red cursor-pointer"
							:aria-label="isRu ? 'Удалить тег' : 'Delete tag'"
							@click="customization.deleteTag(tag.id)"
						>
							<TrashIcon class="size-3" aria-hidden="true" />
						</button>
					</div>
				</div>
				<p v-else class="m-0 text-xs text-secondary">
					{{
						isRu
							? 'Теги ещё не созданы. Создайте первый тег ниже.'
							: 'No tags created yet. Create your first tag below.'
					}}
				</p>

				<!-- Create new tag -->
				<div class="flex flex-col gap-2 rounded-lg border border-solid border-surface-4 bg-surface-2 p-3">
					<div class="flex items-center gap-2">
						<Input
							v-model="newTagLabel"
							class="flex-1"
							:placeholder="isRu ? 'Название тега (например, Vanilla+)' : 'Tag name (e.g., Vanilla+)'"
							@keyup.enter="handleCreateTag"
						/>
						<Button
							size="sm"
							type="colored"
							color="brand"
							:disabled="!newTagLabel.trim()"
							@click="handleCreateTag"
						>
							<PlusIcon class="size-4" aria-hidden="true" />
							{{ isRu ? 'Создать' : 'Create' }}
						</Button>
					</div>
					<div class="flex flex-wrap items-center gap-1.5">
						<button
							v-for="color in TAG_COLOR_PRESETS"
							:key="color"
							type="button"
							class="size-5 rounded-full border-2 border-solid transition-transform cursor-pointer"
							:class="newTagColor === color ? 'scale-110 border-white' : 'border-transparent'"
							:style="{ backgroundColor: color }"
							:aria-label="color"
							@click="newTagColor = color"
						/>
					</div>
				</div>
			</section>

			<div class="flex justify-end pt-1">
				<Button @click="handleClose">{{ isRu ? 'Готово' : 'Done' }}</Button>
			</div>
		</div>
	</NewModal>
</template>
