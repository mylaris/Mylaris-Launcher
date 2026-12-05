import { invoke } from '@tauri-apps/api/core'

export interface OriginalLauncherInfo {
	path: string
	exists: boolean
	has_db: boolean
	is_currently_linked: boolean
	is_locked_by_other_process: boolean
	instances_count: number
	instance_names_preview: string[]
	minecraft_accounts: string[]
	modrinth_accounts_count: number
	skins_count: number
	java_versions_count: number
}

export interface OriginalLauncherSyncResult {
	linked_directory: string | null
	instances_synced: number
	instances_added?: number
	instances_updated?: number
	instances_removed?: number
	minecraft_accounts_imported: number
	modrinth_accounts_imported: number
	skins_imported: number
	requires_restart: boolean
}

export interface OriginalInstanceSyncStatus {
	linked: boolean
	source_dir: string | null
	auto_sync_enabled: boolean
	mirror_deletions: boolean
	tracked_instances_count: number
	last_sync_at: string | null
	last_added: number
	last_updated: number
	last_removed: number
	last_error: string | null
}

export interface OriginalInstancesLiveSyncResult {
	source_dir: string
	added: number
	updated: number
	removed: number
	skipped: number
	unchanged: boolean
	synced_at: string
}

export function getDefaultAppDirectory(): Promise<string> {
	return invoke('plugin:settings|default_app_directory')
}

export function detectOriginalLauncher(
	customPath?: string | null,
): Promise<OriginalLauncherInfo | null> {
	return invoke('plugin:settings|detect_original_launcher', {
		customPath: customPath ?? null,
	})
}

export function linkOriginalLauncher(
	path: string,
	linkInstances: boolean,
	importAccounts: boolean,
): Promise<OriginalLauncherSyncResult> {
	return invoke('plugin:settings|link_original_launcher', {
		path,
		linkInstances,
		importAccounts,
	})
}

export function unlinkOriginalLauncher(): Promise<void> {
	return invoke('plugin:settings|unlink_original_launcher')
}

export function getOriginalInstanceSyncStatus(): Promise<OriginalInstanceSyncStatus> {
	return invoke('plugin:settings|get_original_instance_sync_status')
}

export function syncOriginalLauncherInstances(
	force = true,
): Promise<OriginalInstancesLiveSyncResult> {
	return invoke('plugin:settings|sync_original_launcher_instances', {
		force,
	})
}

export function setOriginalInstanceSyncOptions(
	autoSyncEnabled: boolean,
	mirrorDeletions: boolean,
): Promise<OriginalInstanceSyncStatus> {
	return invoke('plugin:settings|set_original_instance_sync_options', {
		autoSyncEnabled,
		mirrorDeletions,
	})
}

export interface ModrinthSyncStatus {
	autoSyncEnabled: boolean
	backgroundTaskInstalled: boolean
	status:
		| 'up_to_date'
		| 'update_available'
		| 'syncing'
		| 'ready_to_restart'
		| 'conflict'
		| 'error'
		| string
	syncedModrinthVersion: string | null
	syncedUpstreamCommit: string | null
	installedModrinthVersion: string | null
	installedModrinthPath: string | null
	onlineModrinthVersion: string | null
	onlinePubDate: string | null
	onlineNotes: string | null
	latestModrinthVersion: string | null
	targetVersion: string | null
	pendingUpstreamCommit: string | null
	pendingBinaryReady: boolean
	updateAvailable: boolean
	conflictFiles: string[]
	message: string | null
	lastCheckedAt: string | null
	lastSyncAt: string | null
}

export function getModrinthUpdateSyncStatus(
	checkOnline = true,
): Promise<ModrinthSyncStatus> {
	return invoke('plugin:settings|get_modrinth_update_sync_status', { checkOnline })
}

export function startModrinthUpdateSync(force = false): Promise<ModrinthSyncStatus> {
	return invoke('plugin:settings|start_modrinth_update_sync', { force })
}

export function setModrinthAutoSync(enabled: boolean): Promise<ModrinthSyncStatus> {
	return invoke('plugin:settings|set_modrinth_auto_sync', { enabled })
}

export function applyPendingModrinthUpdate(): Promise<void> {
	return invoke('plugin:settings|apply_pending_modrinth_update')
}

export function getSandboxUnavailableReason(): Promise<string | null> {
	return invoke('plugin:settings|settings_sandbox_unavailable_reason')
}

/** Replaces the analytics installation ID with a new random one and returns it. */
export function resetAnalyticsInstallationId(): Promise<string> {
	return invoke('plugin:settings|reset_analytics_installation_id')
}
