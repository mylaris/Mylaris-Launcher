import { invoke } from '@tauri-apps/api/core'
import { ref } from 'vue'

export type CrashSeverity = 'critical' | 'warning' | 'info'

export type CrashAction =
	| { type: 'disableMod'; filePath: string; fileName: string }
	| { type: 'increaseRam'; currentMb: number; recommendedMb: number }
	| { type: 'openLogFile'; path: string; label: string }
	| { type: 'openInstanceSettings'; tab: string }

export interface CrashFinding {
	id: string
	severity: CrashSeverity
	category: string
	title: string
	description: string
	evidence: string | null
	culpritMods: string[]
	actions: CrashAction[]
}

export interface ModDiffEntry {
	fileName: string
	relPath: string
	status: 'added' | 'updated' | 'removed'
}

export interface CrashLogArtifact {
	kind: 'crash_report' | 'hs_err' | 'latest_log' | 'launcher_log' | string
	fileName: string
	fullPath: string
	modifiedSecs: number
	sizeBytes: number
}

export interface CrashReportAnalysis {
	instanceId: string
	instanceName: string
	exitCode: number | null
	analyzedAt: number
	summary: string
	findings: CrashFinding[]
	modDiff: ModDiffEntry[]
	artifacts: CrashLogArtifact[]
	currentMemoryMb: number
	systemTotalMemoryMb: number
	primaryLogExcerpt: string | null
}

export interface MclogsUploadResult {
	id: string
	url: string
	rawUrl: string
}

export async function analyzeCrash(
	instanceId: string,
	exitCode?: number | null,
): Promise<CrashReportAnalysis> {
	return await invoke<CrashReportAnalysis>('plugin:crash-doctor|crash_doctor_analyze', {
		instanceId,
		exitCode: exitCode ?? null,
	})
}

export async function uploadCrashLogsToMclogs(instanceId: string): Promise<MclogsUploadResult> {
	return await invoke<MclogsUploadResult>('plugin:crash-doctor|crash_doctor_upload_mclogs', {
		instanceId,
	})
}

export async function openCrashLogFile(path: string): Promise<void> {
	await invoke('plugin:crash-doctor|crash_doctor_open_file', { path })
}

const AUTO_OPEN_KEY = 'mylaris.crashDoctor.autoOpen'

function readAutoOpen(): boolean {
	try {
		const raw = localStorage.getItem(AUTO_OPEN_KEY)
		if (raw === null) return true
		return raw === 'true'
	} catch {
		return true
	}
}

const autoOpenRef = ref<boolean>(readAutoOpen())

export function useCrashDoctorAutoOpen() {
	const setAutoOpen = (value: boolean) => {
		autoOpenRef.value = value
		try {
			localStorage.setItem(AUTO_OPEN_KEY, value ? 'true' : 'false')
		} catch {
			// Ignore storage quota / privacy mode errors
		}
	}

	return {
		autoOpen: autoOpenRef,
		setAutoOpen,
	}
}
