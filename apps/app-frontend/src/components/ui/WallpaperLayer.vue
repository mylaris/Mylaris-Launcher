<template>
	<div
		v-if="hasActiveWallpaper"
		class="mylaris-wallpaper-layer fixed inset-0 z-0 pointer-events-none overflow-hidden"
		aria-hidden="true"
	>
		<div
			v-if="wallpaperConfig.mode === 'gradient'"
			class="absolute inset-0"
			:style="{
				background: wallpaperConfig.gradientCss,
				...mediaFilterStyle,
			}"
		/>
		<template v-else-if="wallpaperConfig.mode === 'file' && activeWallpaperFile">
			<video
				v-if="activeWallpaperFile.media_type === 'video'"
				:key="activeWallpaperFile.assetUrl"
				:src="activeWallpaperFile.assetUrl"
				class="h-full w-full object-cover"
				:style="mediaFilterStyle"
				autoplay
				loop
				muted
				playsinline
			/>
			<img
				v-else
				:src="activeWallpaperFile.assetUrl"
				class="h-full w-full object-cover"
				:style="mediaFilterStyle"
				alt=""
			/>
		</template>

		<div
			class="absolute inset-0"
			:style="{ backgroundColor: `rgba(8, 6, 14, ${wallpaperConfig.dimOpacity.toFixed(2)})` }"
		/>
	</div>
</template>

<script setup lang="ts">
import { computed } from 'vue'

import { useCustomThemes } from '@/composables/use-custom-themes'

const customThemes = useCustomThemes()
const wallpaperConfig = computed(() => customThemes.wallpaperConfig)
const activeWallpaperFile = computed(() => customThemes.activeWallpaperFile)

const hasActiveWallpaper = computed(() => {
	if (wallpaperConfig.value.mode === 'gradient') return true
	if (wallpaperConfig.value.mode === 'file') return Boolean(activeWallpaperFile.value)
	return false
})

const mediaFilterStyle = computed(() => {
	const blur = wallpaperConfig.value.blurPx
	const sat = wallpaperConfig.value.saturation
	return {
		filter: `blur(${blur}px) saturate(${sat}%)`,
		transform: blur > 0 ? 'scale(1.04)' : 'none',
	}
})
</script>
