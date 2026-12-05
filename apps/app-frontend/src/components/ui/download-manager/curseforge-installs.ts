import { reactive, ref } from 'vue'

export interface CfInstallProgressEvent {
	jobId: string
	title: string
	iconUrl: string | null
	instanceId: string | null
	stage: string
	current: number
	total: number
	progress: number
	error: string | null
}

export interface CurseForgeInstallTask {
	id: string
	title: string
	iconUrl: string | null
	instanceId: string | null
	status: 'running' | 'succeeded' | 'failed'
	stage: string
	current: number
	total: number
	progress: number
	createdAt: string
	finishedAt?: string
	error?: string
}

export const curseForgeInstalls = ref(new Map<string, CurseForgeInstallTask>())

export function applyCurseForgeInstallProgress(event: CfInstallProgressEvent) {
	const existing = curseForgeInstalls.value.get(event.jobId)
	const status: CurseForgeInstallTask['status'] =
		event.stage === 'succeeded' ? 'succeeded' : event.stage === 'failed' ? 'failed' : 'running'
	const nowIso = new Date().toISOString()

	if (existing) {
		existing.title = event.title || existing.title
		existing.iconUrl = event.iconUrl ?? existing.iconUrl
		existing.instanceId = event.instanceId ?? existing.instanceId
		existing.stage = event.stage
		existing.current = event.current
		existing.total = event.total
		existing.progress = event.progress
		existing.status = status
		if (event.error) {
			existing.error = event.error
		}
		if (status !== 'running') {
			existing.finishedAt = nowIso
		}
		return
	}

	const task = reactive<CurseForgeInstallTask>({
		id: event.jobId,
		title: event.title,
		iconUrl: event.iconUrl,
		instanceId: event.instanceId,
		status,
		stage: event.stage,
		current: event.current,
		total: event.total,
		progress: event.progress,
		createdAt: nowIso,
		finishedAt: status !== 'running' ? nowIso : undefined,
		error: event.error ?? undefined,
	})
	curseForgeInstalls.value.set(event.jobId, task)
}
