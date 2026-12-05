import { invoke } from '@tauri-apps/api/core'

export const CF_CLASS_MODS = 6
export const CF_CLASS_MODPACKS = 4471
export const CF_CLASS_RESOURCEPACKS = 12
export const CF_CLASS_SHADERS = 6552

export interface CfKeyStatus {
	configured: boolean
	source: string
	maskedKey: string | null
}

export interface CfSearchParams {
	query?: string | null
	classId?: number | null
	gameVersion?: string | null
	gameVersions?: string[] | null
	modLoaderType?: number | null
	modLoaderTypes?: number[] | null
	categoryId?: number | null
	categoryIds?: number[] | null
	sortField?: number | null
	sortOrder?: 'asc' | 'desc' | null
	index?: number
	pageSize?: number
}

export interface CfAuthor {
	id: number
	name: string
	url?: string | null
}

export interface CfLogo {
	id: number
	title?: string | null
	thumbnailUrl?: string | null
	url?: string | null
}

export interface CfCategory {
	id: number
	name: string
	slug?: string | null
	iconUrl?: string | null
	isClass?: boolean | null
	classId?: number | null
	parentCategoryId?: number | null
	displayIndex?: number | null
}

export interface CfFileHash {
	value: string
	algo: number
}

export interface CfFile {
	id: number
	modId: number
	displayName: string
	fileName: string
	releaseType: number
	fileDate: string
	fileLength: number
	downloadCount: number
	downloadUrl?: string | null
	gameVersions: string[]
	hashes: CfFileHash[]
}

export interface CfModLinks {
	websiteUrl?: string | null
	wikiUrl?: string | null
	issuesUrl?: string | null
	sourceUrl?: string | null
}

export interface CfMod {
	id: number
	gameId: number
	name: string
	slug: string
	links?: CfModLinks | null
	summary: string
	status: number
	downloadCount: number
	isFeatured?: boolean | null
	primaryCategoryId?: number | null
	categories: CfCategory[]
	classId?: number | null
	authors: CfAuthor[]
	logo?: CfLogo | null
	latestFiles: CfFile[]
	dateCreated?: string | null
	dateModified?: string | null
	dateReleased?: string | null
	allowModDistribution?: boolean | null
}

export interface CfPagination {
	index: number
	pageSize: number
	resultCount: number
	totalCount: number
}

export interface CfSearchResponse {
	data: CfMod[]
	pagination: CfPagination
}

export interface CfFilesResponse {
	data: CfFile[]
	pagination?: CfPagination | null
}

export interface CfBlockedFile {
	projectId: number
	fileId: number
	fileName: string
	downloadPageUrl: string
	sha1?: string | null
	classId?: number | null
}

export interface CfInstallModResult {
	installedPath: string | null
	fileName: string
	blockedFile: CfBlockedFile | null
	blockedFiles: CfBlockedFile[]
	installedDependencies: string[]
	mirroredFromModrinth: number
}

export interface CfInstallModpackResult {
	instanceId: string
	instanceName: string
	installedFiles: number
	blockedFiles: CfBlockedFile[]
	installedDependencies: string[]
	mirroredFromModrinth: number
}

export interface CfClaimDownloadsResult {
	claimedFileIds: number[]
	claimedFileNames: string[]
	remainingCount: number
}

export async function cfGetApiKeyStatus(): Promise<CfKeyStatus> {
	return await invoke('plugin:curseforge|cf_get_api_key_status')
}

export async function cfSetApiKey(apiKey: string | null): Promise<CfKeyStatus> {
	return await invoke('plugin:curseforge|cf_set_api_key', { apiKey })
}

export async function cfSearch(params: CfSearchParams): Promise<CfSearchResponse> {
	return await invoke('plugin:curseforge|cf_search', { params })
}

export async function cfGetCategories(classId: number): Promise<CfCategory[]> {
	return await invoke('plugin:curseforge|cf_get_categories', { classId })
}

export async function cfGetMod(modId: number): Promise<CfMod> {
	return await invoke('plugin:curseforge|cf_get_mod', { modId })
}

export async function cfGetModDescription(modId: number): Promise<string> {
	return await invoke('plugin:curseforge|cf_get_mod_description', { modId })
}

export async function cfGetModFiles(params: {
	modId: number
	gameVersion?: string | null
	modLoaderType?: number | null
	index?: number
	pageSize?: number
}): Promise<CfFilesResponse> {
	return await invoke('plugin:curseforge|cf_get_mod_files', params)
}

export async function cfInstallModFile(
	instanceId: string,
	modId: number,
	fileId: number,
): Promise<CfInstallModResult> {
	return await invoke('plugin:curseforge|cf_install_mod_file', {
		instanceId,
		modId,
		fileId,
	})
}

export async function cfInstallModpack(
	modId: number,
	fileId: number,
	customName?: string | null,
): Promise<CfInstallModpackResult> {
	return await invoke('plugin:curseforge|cf_install_modpack', {
		modId,
		fileId,
		customName: customName ?? null,
	})
}

export async function cfInstallModToNewInstance(
	modId: number,
	fileId: number,
	instanceName?: string | null,
	gameVersion?: string | null,
	modLoader?: number | null,
): Promise<CfInstallModpackResult> {
	return await invoke('plugin:curseforge|cf_install_mod_to_new_instance', {
		modId,
		fileId,
		instanceName: instanceName ?? null,
		gameVersion: gameVersion ?? null,
		modLoader: modLoader ?? null,
	})
}

export async function cfCreateDesktopShortcut(): Promise<string> {
	return await invoke('plugin:curseforge|cf_create_desktop_shortcut')
}

export async function cfClaimBlockedFromDownloads(
	instanceId: string,
	pending: CfBlockedFile[],
): Promise<CfClaimDownloadsResult> {
	return await invoke('plugin:curseforge|cf_claim_blocked_from_downloads', {
		instanceId,
		pending,
	})
}
