import { computed, onScopeDispose, ref } from 'vue'

import { get_all } from '@/helpers/process'
import { type AppEvents, injectAppEvents } from '@/providers/app-events'

interface RunningProcessInfo {
	uuid: string
	instance_id: string
}

const runningProcesses = ref<RunningProcessInfo[]>([])
const runningInstanceCounts = ref<Map<string, number>>(new Map())
const runningInstanceIds = computed(() => new Set(runningInstanceCounts.value.keys()))
let initialized = false
let inFlightRefresh: Promise<void> | null = null
let refreshPending = false
let activeSubscribers = 0
let unsubscribeProcessEvent: (() => void) | null = null

export async function refreshRunningProcesses(): Promise<void> {
	if (inFlightRefresh) {
		refreshPending = true
		return inFlightRefresh
	}
	inFlightRefresh = (async () => {
		try {
			const processes = ((await get_all()) ?? []) as RunningProcessInfo[]
			const counts = new Map<string, number>()
			for (const process of processes) {
				counts.set(process.instance_id, (counts.get(process.instance_id) ?? 0) + 1)
			}
			runningProcesses.value = processes
			runningInstanceCounts.value = counts
			initialized = true
		} catch (error) {
			console.warn('Failed to refresh running processes:', error)
		} finally {
			inFlightRefresh = null
			if (refreshPending) {
				refreshPending = false
				void refreshRunningProcesses()
			}
		}
	})()
	return inFlightRefresh
}

function handleProcessEvent(event: { instance_id?: string; event?: string }): void {
	if (event.event === 'launched' && event.instance_id) {
		const next = new Map(runningInstanceCounts.value)
		next.set(event.instance_id, (next.get(event.instance_id) ?? 0) + 1)
		runningInstanceCounts.value = next
		void refreshRunningProcesses()
		return
	}
	if (event.event === 'finished') {
		void refreshRunningProcesses()
	}
}

export function useRunningProcesses(events: AppEvents = injectAppEvents()) {
	activeSubscribers += 1
	if (!unsubscribeProcessEvent) {
		unsubscribeProcessEvent = events.on('process', handleProcessEvent)
	}
	if (!initialized && !inFlightRefresh) {
		void refreshRunningProcesses()
	}

	onScopeDispose(() => {
		activeSubscribers = Math.max(0, activeSubscribers - 1)
		if (activeSubscribers === 0) {
			if (unsubscribeProcessEvent) {
				unsubscribeProcessEvent()
				unsubscribeProcessEvent = null
			}
			initialized = false
		}
	})

	function isInstanceRunning(instanceId: string) {
		return computed(() => (runningInstanceCounts.value.get(instanceId) ?? 0) > 0)
	}

	function getInstanceProcessCount(instanceId: string) {
		return computed(() => runningInstanceCounts.value.get(instanceId) ?? 0)
	}

	return {
		runningProcesses,
		runningInstanceIds,
		runningInstanceCounts,
		isInstanceRunning,
		getInstanceProcessCount,
		refreshRunningProcesses,
	}
}
