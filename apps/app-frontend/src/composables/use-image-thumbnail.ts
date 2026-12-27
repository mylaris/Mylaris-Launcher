import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { type MaybeRefOrGetter, ref, toValue, watch } from 'vue'

const MAX_CONCURRENCY = 3
const MAX_CACHE_ENTRIES = 500

const urlCache = new Map<string, string>()
const inFlight = new Map<string, Promise<string>>()
const pendingQueue: Array<() => void> = []
let activeCount = 0

function readCached(key: string): string | undefined {
	const value = urlCache.get(key)
	if (value === undefined) return undefined
	urlCache.delete(key)
	urlCache.set(key, value)
	return value
}

function writeCached(key: string, value: string): void {
	if (urlCache.has(key)) {
		urlCache.delete(key)
	} else if (urlCache.size >= MAX_CACHE_ENTRIES) {
		const oldestKey = urlCache.keys().next().value
		if (oldestKey !== undefined) {
			urlCache.delete(oldestKey)
		}
	}
	urlCache.set(key, value)
}

function runWithLimit<T>(task: () => Promise<T>): Promise<T> {
	return new Promise<T>((resolve, reject) => {
		const execute = () => {
			activeCount += 1
			task()
				.then(resolve, reject)
				.finally(() => {
					activeCount -= 1
					const next = pendingQueue.shift()
					if (next) next()
				})
		}

		if (activeCount < MAX_CONCURRENCY) {
			execute()
		} else {
			pendingQueue.push(execute)
		}
	})
}

function fetchThumbnail(cacheKey: string, source: string, pixels: number): Promise<string> {
	const existing = inFlight.get(cacheKey)
	if (existing) return existing

	const promise = runWithLimit(async () => {
		try {
			const url = await invoke<string>('plugin:utils|get_image_thumbnail', {
				path: source,
				size: pixels,
			})
			writeCached(cacheKey, url)
			return url
		} catch (error) {
			console.warn('Could not create image thumbnail', error)
			return convertFileSrc(source)
		}
	}).finally(() => {
		inFlight.delete(cacheKey)
	})

	inFlight.set(cacheKey, promise)
	return promise
}

export function useImageThumbnail(
	path: MaybeRefOrGetter<string | null | undefined>,
	size: MaybeRefOrGetter<number>,
	revision: MaybeRefOrGetter<string | number | undefined> = undefined,
) {
	const thumbnail = ref<string>()
	watch(
		[() => toValue(path), () => toValue(size), () => toValue(revision)],
		([source, pixels, rev], [previousSource, previousPixels], onCleanup) => {
			if (source !== previousSource || pixels !== previousPixels) thumbnail.value = undefined
			if (!source) return
			const cacheKey = `${source}|${pixels}|${rev ?? ''}`
			const cached = readCached(cacheKey)
			if (cached !== undefined) {
				thumbnail.value = cached
				return
			}
			let active = true
			onCleanup(() => {
				active = false
			})
			void fetchThumbnail(cacheKey, source, pixels).then((url) => {
				if (active) thumbnail.value = url
			})
		},
		{ immediate: true },
	)
	return thumbnail
}
