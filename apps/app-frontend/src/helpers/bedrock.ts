import { invoke } from '@tauri-apps/api/core'

export type BedrockEdition = 'release' | 'preview'

export interface BedrockInstallation {
	edition: BedrockEdition
	installed: boolean
	version: string | null
	packageFamilyName: string
	appId: string | null
	installLocation: string | null
	dataDir: string | null
	dataDirExists: boolean
	isRunning: boolean
	storeUrl: string
}

export interface BedrockStatus {
	supported: boolean
	installations: BedrockInstallation[]
}

export function bedrockGetStatus(): Promise<BedrockStatus> {
	return invoke<BedrockStatus>('plugin:bedrock|bedrock_get_status')
}

export function bedrockLaunch(edition: BedrockEdition): Promise<void> {
	return invoke<void>('plugin:bedrock|bedrock_launch', { edition })
}

export function bedrockOpenDataDir(edition: BedrockEdition): Promise<void> {
	return invoke<void>('plugin:bedrock|bedrock_open_data_dir', { edition })
}

export function bedrockOpenStore(edition: BedrockEdition): Promise<void> {
	return invoke<void>('plugin:bedrock|bedrock_open_store', { edition })
}
