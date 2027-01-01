import { invoke } from '@tauri-apps/api/core'

export interface ThemeFile {
	file_name: string
	content: string
	modified: number | null
}

export interface WallpaperFile {
	file_name: string
	file_path: string
	media_type: 'image' | 'video' | string
	size_bytes: number
	modified: number | null
}

export async function getThemesDir(): Promise<string> {
	return await invoke('plugin:themes|themes_get_dir')
}

export async function listThemeFiles(onlyFiles?: string[]): Promise<ThemeFile[]> {
	return await invoke('plugin:themes|themes_list', onlyFiles !== undefined ? { onlyFiles } : {})
}

export async function saveThemeFile(fileName: string, content: string): Promise<string> {
	return await invoke('plugin:themes|themes_save', { fileName, content })
}

export async function deleteThemeFile(fileName: string): Promise<void> {
	return await invoke('plugin:themes|themes_delete', { fileName })
}

export async function fetchThemeUrl(url: string): Promise<string> {
	return await invoke('plugin:themes|themes_fetch_url', { url })
}

export async function openThemesDir(): Promise<void> {
	return await invoke('plugin:themes|themes_open_dir')
}

export async function listWallpaperFiles(): Promise<WallpaperFile[]> {
	return await invoke('plugin:themes|themes_list_wallpapers')
}

export async function importWallpaperFile(sourcePath: string): Promise<WallpaperFile> {
	return await invoke('plugin:themes|themes_import_wallpaper', { sourcePath })
}

export async function deleteWallpaperFile(fileName: string): Promise<void> {
	return await invoke('plugin:themes|themes_delete_wallpaper', { fileName })
}

export async function listInstanceCovers(): Promise<Record<string, string>> {
	return await invoke('plugin:themes|themes_list_instance_covers')
}

export async function importInstanceCover(
	instanceId: string,
	sourcePath: string,
): Promise<string> {
	return await invoke('plugin:themes|themes_import_instance_cover', { instanceId, sourcePath })
}

export async function removeInstanceCover(instanceId: string): Promise<void> {
	return await invoke('plugin:themes|themes_remove_instance_cover', { instanceId })
}
