<script setup lang="ts" generic="T extends string">
import { MoonIcon, RadioButtonCheckedIcon, RadioButtonIcon, SunIcon } from '@modrinth/assets'

import { defineMessages, useVIntl } from '#ui/composables/i18n'

const { formatMessage } = useVIntl()

const { ariaLabel, modelValue, themeOptions, systemThemeColor, preferredDarkTheme } = defineProps<{
	ariaLabel: string
	modelValue: T
	themeOptions: readonly T[]
	systemThemeColor: T
	preferredDarkTheme: T
}>()

const emit = defineEmits<{
	'update:modelValue': [theme: T]
}>()

const themeLabels = defineMessages({
	system: {
		id: 'settings.display.theme.system',
		defaultMessage: 'Sync with system',
	},
	light: {
		id: 'settings.display.theme.light',
		defaultMessage: 'Light',
	},
	dark: {
		id: 'settings.display.theme.dark',
		defaultMessage: 'Dark',
	},
	oled: {
		id: 'settings.display.theme.oled',
		defaultMessage: 'OLED',
	},
	retro: {
		id: 'settings.display.theme.retro',
		defaultMessage: 'Retro',
	},
})

const customThemeDisplayNames: Record<string, string> = {
	'pastel-purple': 'Pastel Purple',
	'catppuccin-mocha': 'Catppuccin Mocha',
	dracula: 'Dracula',
	nord: 'Nord',
	'rose-pine': 'Rosé Pine',
}

const themeTooltips = defineMessages({
	preferredLight: {
		id: 'settings.display.theme.preferred-light-theme',
		defaultMessage: 'Preferred light theme',
	},
	preferredDark: {
		id: 'settings.display.theme.preferred-dark-theme',
		defaultMessage: 'Preferred dark theme',
	},
})

function formatTheme(theme: T): string {
	if (theme in customThemeDisplayNames) {
		return customThemeDisplayNames[theme]
	}
	const message = themeLabels[theme as keyof typeof themeLabels]
	return message ? formatMessage(message) : theme
}

function getPreviewClass(option: T): string {
	const base = option === 'system' ? systemThemeColor : option
	return base.endsWith('-mode') ? base : `${base}-mode`
}
</script>

<template>
	<div class="theme-options" role="group" :aria-label="ariaLabel">
		<button
			v-for="option in themeOptions"
			:key="option"
			type="button"
			class="preview-radio cursor-pointer transition-[filter,transform] hover:brightness-[--hover-brightness] focus-visible:brightness-[--hover-brightness] active:scale-95"
			:class="{ selected: modelValue === option }"
			:aria-pressed="modelValue === option"
			@click="emit('update:modelValue', option)"
		>
			<div class="preview" :class="getPreviewClass(option)" aria-hidden="true">
				<div class="example-card rounded-lg border border-surface-4 bg-surface-3">
					<div class="example-icon">
						<span class="example-accent"></span>
					</div>
					<div class="example-text-1"></div>
					<div class="example-text-2"></div>
				</div>
			</div>
			<div class="label">
				<RadioButtonCheckedIcon
					v-if="modelValue === option"
					class="radio shrink-0"
					aria-hidden="true"
				/>
				<RadioButtonIcon v-else class="radio shrink-0" aria-hidden="true" />
				{{ formatTheme(option) }}
				<SunIcon
					v-if="'light' === option"
					v-tooltip="formatMessage(themeTooltips.preferredLight)"
					class="theme-icon shrink-0"
					aria-hidden="true"
				/>
				<MoonIcon
					v-else-if="option === preferredDarkTheme"
					v-tooltip="formatMessage(themeTooltips.preferredDark)"
					class="theme-icon shrink-0"
					aria-hidden="true"
				/>
			</div>
		</button>
	</div>
</template>

<style scoped>
.theme-options {
	display: grid;
	grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr));
	gap: var(--gap-lg);
}

.preview-radio {
	width: 100% !important;
	border-radius: var(--radius-md);
	padding: 0;
	overflow: hidden;
	border: 1px solid var(--color-divider);
	background-color: var(--color-button-bg);
	color: var(--color-base);
	display: flex;
	flex-direction: column;
	outline: 2px solid transparent;

	&.selected {
		color: var(--color-contrast);

		.label .radio {
			color: var(--color-brand);
		}

		.label .theme-icon {
			color: var(--color-text);
		}

		&.pastel-purple-mode {
			@extend .pastel-purple-mode;
		}

		&.catppuccin-mocha-mode {
			@extend .catppuccin-mocha-mode;
		}

		&.dracula-mode {
			@extend .dracula-mode;
		}

		&.nord-mode {
			@extend .nord-mode;
		}

		&.rose-pine-mode {
			@extend .rose-pine-mode;
		}
	}

	.preview {
		background-color: var(--color-bg);
		padding: 1.5rem;
		outline: 2px solid transparent;
		background-color: var(--surface-3);
		border-color: var(--surface-4);
		width: 100%;

		.example-card {
			margin: 0;
			padding: 1rem;
			display: grid;
			grid-template: 'icon text1' 'icon text2';
			grid-template-columns: auto 1fr;
			gap: 0.5rem;
			outline: 2px solid transparent;
			min-height: 0;

			.example-icon {
				grid-area: icon;
				width: 2rem;
				height: 2rem;
				background-color: var(--color-button-bg);
				border-radius: var(--radius-sm);
				outline: 2px solid transparent;
				display: flex;
				align-items: center;
				justify-content: center;

				.example-accent {
					width: 0.9rem;
					height: 0.9rem;
					border-radius: var(--radius-xs);
					background-color: var(--color-brand);
				}
			}

			.example-text-1,
			.example-text-2 {
				height: 0.5rem;
				border-radius: var(--radius-sm);
				outline: 2px solid transparent;
			}

			.example-text-1 {
				grid-area: text1;
				width: 100%;
				background-color: var(--color-base);
			}

			.example-text-2 {
				grid-area: text2;
				width: 60%;
				background-color: var(--color-secondary);
			}
		}
	}

	.label {
		display: flex;
		align-items: center;
		text-align: left;
		flex-grow: 1;
		padding: var(--gap-md) var(--gap-lg);

		.radio {
			margin-right: 0.5rem;
		}

		.theme-icon {
			color: var(--color-secondary);
			margin-left: 0.25rem;
		}
	}
}
</style>
