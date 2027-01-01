import { convertFileSrc } from '@tauri-apps/api/core'
import { reactive, ref, watch } from 'vue'

import {
	importInstanceCover,
	listInstanceCovers,
	removeInstanceCover,
} from '@/helpers/themes'

export interface LibraryTag {
	id: string
	label: string
	color: string
}

export const TAG_COLOR_PRESETS = [
	'#b98eff',
	'#f472b6',
	'#38bdf8',
	'#34d399',
	'#f59e0b',
	'#fb7185',
	'#818cf8',
	'#2dd4bf',
] as const

const TAGS_STORAGE_KEY = 'mylaris-library-tags'
const INSTANCE_TAGS_STORAGE_KEY = 'mylaris-instance-tags'
const WIDE_COVERS_STORAGE_KEY = 'mylaris-wide-cover-cards'

function readTags(): LibraryTag[] {
	try {
		const raw = window.localStorage.getItem(TAGS_STORAGE_KEY)
		if (!raw) return []
		const parsed = JSON.parse(raw)
		if (!Array.isArray(parsed)) return []
		return parsed.filter(
			(item): item is LibraryTag =>
				Boolean(item) &&
				typeof item.id === 'string' &&
				typeof item.label === 'string' &&
				typeof item.color === 'string',
		)
	} catch {
		return []
	}
}

function readInstanceTags(): Record<string, string[]> {
	try {
		const raw = window.localStorage.getItem(INSTANCE_TAGS_STORAGE_KEY)
		if (!raw) return {}
		const parsed = JSON.parse(raw)
		if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {}
		const out: Record<string, string[]> = {}
		for (const [instanceId, value] of Object.entries(parsed)) {
			if (Array.isArray(value)) {
				out[instanceId] = value.filter((id): id is string => typeof id === 'string')
			}
		}
		return out
	} catch {
		return {}
	}
}

function readWideCovers(): boolean {
	try {
		return window.localStorage.getItem(WIDE_COVERS_STORAGE_KEY) === 'true'
	} catch {
		return false
	}
}

function writeStorage(key: string, value: string): void {
	try {
		window.localStorage.setItem(key, value)
	} catch {
		// storage blocked or full
	}
}

const tags = ref<LibraryTag[]>(readTags())
const instanceTags = ref<Record<string, string[]>>(readInstanceTags())
const wideCoverCards = ref<boolean>(readWideCovers())
const covers = ref<Record<string, string>>({})
const coverRevision = ref<number>(0)
const activeTagIds = ref<string[]>([])
const editorTarget = ref<{ instanceId: string; instanceName: string } | null>(null)
const coversInitialized = ref(false)

watch(
	tags,
	(next) => {
		writeStorage(TAGS_STORAGE_KEY, JSON.stringify(next))
	},
	{ deep: true },
)

watch(
	instanceTags,
	(next) => {
		writeStorage(INSTANCE_TAGS_STORAGE_KEY, JSON.stringify(next))
	},
	{ deep: true },
)

watch(wideCoverCards, (next) => {
	writeStorage(WIDE_COVERS_STORAGE_KEY, String(next))
})

async function refreshCovers(): Promise<void> {
	const map = await listInstanceCovers()
	covers.value = map
	coverRevision.value += 1
}

async function initCovers(): Promise<void> {
	if (coversInitialized.value) return
	coversInitialized.value = true
	try {
		await refreshCovers()
	} catch (error) {
		console.warn('Failed to load instance covers:', error)
	}
}

function getCoverUrl(instanceId: string): string | null {
	const path = covers.value[instanceId]
	if (!path) return null
	return `${convertFileSrc(path)}?v=${coverRevision.value}`
}

async function setCover(instanceId: string, sourcePath: string): Promise<string> {
	const destPath = await importInstanceCover(instanceId, sourcePath)
	covers.value = {
		...covers.value,
		[instanceId]: destPath,
	}
	coverRevision.value += 1
	return destPath
}

async function clearCover(instanceId: string): Promise<void> {
	await removeInstanceCover(instanceId)
	const next = { ...covers.value }
	delete next[instanceId]
	covers.value = next
	coverRevision.value += 1
}

function createTag(label: string, color: string): LibraryTag {
	const trimmed = label.trim().slice(0, 32)
	const safeColor = /^#[0-9a-fA-F]{6}$/.test(color.trim()) ? color.trim() : TAG_COLOR_PRESETS[0]
	const tag: LibraryTag = {
		id: `tag-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
		label: trimmed || 'Tag',
		color: safeColor,
	}
	tags.value = [...tags.value, tag]
	return tag
}

function deleteTag(tagId: string): void {
	tags.value = tags.value.filter((t) => t.id !== tagId)
	activeTagIds.value = activeTagIds.value.filter((id) => id !== tagId)
	const nextMap: Record<string, string[]> = {}
	for (const [instanceId, ids] of Object.entries(instanceTags.value)) {
		const filtered = ids.filter((id) => id !== tagId)
		if (filtered.length > 0) {
			nextMap[instanceId] = filtered
		}
	}
	instanceTags.value = nextMap
}

function toggleInstanceTag(instanceId: string, tagId: string): void {
	const current = new Set(instanceTags.value[instanceId] ?? [])
	if (current.has(tagId)) {
		current.delete(tagId)
	} else {
		current.add(tagId)
	}
	const next = { ...instanceTags.value }
	if (current.size === 0) {
		delete next[instanceId]
	} else {
		next[instanceId] = [...current]
	}
	instanceTags.value = next
}

function getInstanceTags(instanceId: string): LibraryTag[] {
	const ids = instanceTags.value[instanceId]
	if (!ids || ids.length === 0) return []
	const byId = new Map(tags.value.map((t) => [t.id, t]))
	return ids.map((id) => byId.get(id)).filter((t): t is LibraryTag => Boolean(t))
}

function toggleActiveTagFilter(tagId: string): void {
	if (activeTagIds.value.includes(tagId)) {
		activeTagIds.value = activeTagIds.value.filter((id) => id !== tagId)
	} else {
		activeTagIds.value = [...activeTagIds.value, tagId]
	}
}

function clearActiveTagFilter(): void {
	activeTagIds.value = []
}

function matchesTagFilter(instanceId: string): boolean {
	if (activeTagIds.value.length === 0) return true
	const assigned = new Set(instanceTags.value[instanceId] ?? [])
	return activeTagIds.value.every((id) => assigned.has(id))
}

function openCustomizeModal(instanceId: string, instanceName: string): void {
	editorTarget.value = { instanceId, instanceName }
}

function closeCustomizeModal(): void {
	editorTarget.value = null
}

const libraryCustomizationState = reactive({
	tags,
	instanceTags,
	wideCoverCards,
	covers,
	coverRevision,
	activeTagIds,
	editorTarget,
	initCovers,
	refreshCovers,
	getCoverUrl,
	setCover,
	clearCover,
	createTag,
	deleteTag,
	toggleInstanceTag,
	getInstanceTags,
	toggleActiveTagFilter,
	clearActiveTagFilter,
	matchesTagFilter,
	openCustomizeModal,
	closeCustomizeModal,
})

export function useLibraryCustomization() {
	return libraryCustomizationState
}
