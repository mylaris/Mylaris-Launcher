import { injectNotificationManager } from '@modrinth/ui'
import { computed, type MaybeRefOrGetter, ref, toValue, watch } from 'vue'
import { useRouter } from 'vue-router'

import { useAppEvent } from '@/composables/use-app-event'
import { handleSevereError } from '@/composables/use-error.js'
import { useRunningProcesses } from '@/composables/use-running-processes'
import { kill, run } from '@/helpers/instance'
import type { GameInstance } from '@/helpers/types'
import { showInstanceInFolder } from '@/helpers/utils.js'

type ProcessEvent = 'installing' | 'launched' | 'finished'

export type InstanceCard = {
	instance: GameInstance
	playing: boolean
	play: (event: MouseEvent | null) => Promise<void>
	stop: (event: MouseEvent | null) => Promise<void>
	addContent: () => Promise<void>
	seeInstance: () => Promise<void>
	openFolder: () => Promise<void>
}

export function useInstanceActions(
	instanceSource: MaybeRefOrGetter<GameInstance>,
	options: { beforeNavigate?: () => boolean } = {},
) {
	const { handleError } = injectNotificationManager()
	const router = useRouter()
	const instance = computed(() => toValue(instanceSource))

	const { runningInstanceIds, runningInstanceCounts, refreshRunningProcesses } =
		useRunningProcesses()
	const stoppedOptimistically = ref(false)
	const runningCount = computed(() =>
		stoppedOptimistically.value ? 0 : (runningInstanceCounts.value.get(instance.value.id) ?? 0),
	)
	const runningInBackend = computed(() => runningInstanceIds.value.has(instance.value.id))
	watch(runningInBackend, (running) => {
		if (!running) {
			stoppedOptimistically.value = false
		}
	})
	const playing = computed(() => !stoppedOptimistically.value && runningInBackend.value)
	const loading = ref(false)
	const currentEvent = ref<ProcessEvent | null>(null)
	const modLoading = computed(
		() =>
			loading.value ||
			currentEvent.value === 'installing' ||
			(currentEvent.value === 'launched' && !playing.value),
	)
	const installing = computed(() => instance.value.install_stage.includes('installing'))

	const navigate = async (to: Parameters<typeof router.push>[0]) => {
		if (options.beforeNavigate && !options.beforeNavigate()) return
		await router.push(to)
	}

	const checkProcess = async () => {
		await refreshRunningProcesses()
	}

	const play = async (event: MouseEvent | null) => {
		event?.stopPropagation()
		if (instance.value.launch_blocked || installing.value || modLoading.value) return
		loading.value = true
		await run(instance.value.id)
			.then(() => refreshRunningProcesses())
			.catch((err) => handleSevereError(err, { instanceId: instance.value.id }))
		loading.value = false
	}

	const stop = async (event: MouseEvent | null) => {
		event?.stopPropagation()
		stoppedOptimistically.value = true

		await kill(instance.value.id).catch((err) => {
			stoppedOptimistically.value = false
			handleError(err)
		})
	}

	const seeInstance = async () => {
		if (installing.value) return
		await navigate(`/instance/${encodeURIComponent(instance.value.id)}`)
	}

	const openFolder = async () => {
		await showInstanceInFolder(instance.value.id)
	}

	const addContent = async () => {
		if (instance.value.content_locked || installing.value || modLoading.value) return
		await navigate({
			path: `/browse/${instance.value.loader === 'vanilla' ? 'datapack' : 'mod'}`,
			query: { i: instance.value.id },
		})
	}

	useAppEvent('process', (event) => {
		if (event.instance_id === instance.value.id) {
			currentEvent.value = event.event
			if (event.event === 'launched' || event.event === 'finished') {
				stoppedOptimistically.value = false
			}
		}
	})

	const card = computed<InstanceCard>(() => ({
		instance: instance.value,
		playing: playing.value,
		play,
		stop,
		addContent,
		seeInstance,
		openFolder,
	}))

	return {
		playing,
		runningCount,
		loading,
		modLoading,
		installing,
		checkProcess,
		play,
		stop,
		seeInstance,
		openFolder,
		addContent,
		card,
	}
}
