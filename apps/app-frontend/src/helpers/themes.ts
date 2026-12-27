import { invoke } from '@tauri-apps/api/core'

export interface ThemeFile {
	file_name: string
	content: string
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
