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
	minecraft_accounts_imported: number
	modrinth_accounts_imported: number
	skins_imported: number
	requires_restart: boolean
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

export function getSandboxUnavailableReason(): Promise<string | null> {
	return invoke('plugin:settings|settings_sandbox_unavailable_reason')
}

/** Replaces the analytics installation ID with a new random one and returns it. */
export function resetAnalyticsInstallationId(): Promise<string> {
	return invoke('plugin:settings|reset_analytics_installation_id')
}
