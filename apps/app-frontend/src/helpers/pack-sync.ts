import {
	get_default_launcher_path,
	get_importable_instances,
	import_instance,
} from '@/helpers/import.js'
import { list as listInstances, sync_content_files } from '@/helpers/instance'

export interface SyncPacksResult {
	syncedCount: number
	importedCount: number
}

/**
 * Synchronizes content files across all managed instances and imports any
 * newly discovered CurseForge Launcher instances not yet tracked by Mylaris.
 */
export async function syncAllPacksAndImportCurseForge(): Promise<SyncPacksResult> {
	const currentInstances = await listInstances()
	let syncedCount = 0
	const concurrency = Math.min(4, currentInstances.length)
	if (concurrency > 0) {
		let nextIndex = 0
		const workers = Array.from({ length: concurrency }, async () => {
			while (nextIndex < currentInstances.length) {
				const inst = currentInstances[nextIndex++]
				await sync_content_files(inst.id)
				syncedCount++
			}
		})
		await Promise.all(workers)
	}

	let importedCount = 0
	try {
		const cfDefaultPath = await get_default_launcher_path('Curseforge')
		if (cfDefaultPath) {
			const existingNames = new Set(
				currentInstances.map((inst) => inst.name.trim().toLowerCase()),
			)
			const importables: string[] = await get_importable_instances('Curseforge', cfDefaultPath)
			for (const folder of importables) {
				if (!existingNames.has(folder.trim().toLowerCase())) {
					await import_instance('Curseforge', cfDefaultPath, folder)
					importedCount++
				}
			}
		}
	} catch {
		// Local CurseForge Launcher installation is optional.
	}

	return { syncedCount, importedCount }
}
