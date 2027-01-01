<template>
	<div
		v-if="!playing"
		class="flex items-center justify-between gap-3 rounded-xl border border-divider bg-bg-raised px-4 py-2.5 text-sm text-secondary"
	>
		<div class="flex items-center gap-2">
			<span class="size-2 rounded-full bg-surface-5" />
			<span>
				{{
					isRu
						? 'Монитор процесса: инстанс не запущен'
						: 'Process Monitor: instance is not running'
				}}
			</span>
		</div>
	</div>

	<div
		v-else
		class="flex flex-col gap-3 rounded-xl border border-divider bg-bg-raised px-4 py-3 text-sm"
	>
		<div class="flex flex-wrap items-center justify-between gap-2">
			<div class="flex flex-wrap items-center gap-2.5">
				<span
					class="size-2.5 rounded-full"
					:class="stats?.high_memory_warning ? 'bg-orange animate-pulse' : 'bg-green'"
				/>
				<span class="font-semibold text-contrast">
					{{ isRu ? 'Монитор процесса' : 'Process Monitor' }}
				</span>
				<span v-if="stats?.pids?.length" class="rounded-md bg-surface-4 px-2 py-0.5 text-xs text-secondary">
					PID: {{ stats.pids.join(', ') }}
				</span>
				<span
					v-if="stats && stats.process_count > 1"
					class="rounded-md bg-surface-4 px-2 py-0.5 text-xs text-secondary"
				>
					{{ isRu ? `Процессов: ${stats.process_count}` : `Processes: ${stats.process_count}` }}
				</span>
				<span v-if="stats" class="text-xs text-secondary">
					{{ isRu ? 'Аптайм' : 'Uptime' }}: {{ formatUptime(stats.uptime_secs) }}
				</span>
			</div>

			<button
				type="button"
				class="rounded-md border border-divider bg-surface-3 px-2.5 py-1 text-xs font-medium text-secondary transition-colors hover:bg-surface-4 hover:text-contrast"
				@click="collapsed = !collapsed"
			>
				{{
					collapsed
						? isRu
							? 'Развернуть'
							: 'Expand'
						: isRu
							? 'Свернуть'
							: 'Collapse'
				}}
			</button>
		</div>

		<div
			v-if="stats?.high_memory_warning"
			class="flex items-start gap-2 rounded-lg border border-orange/40 bg-orange/10 px-3 py-2 text-xs text-orange"
		>
			<IssuesIcon class="mt-0.5 size-4 shrink-0" />
			<span>{{ warningMessage }}</span>
		</div>

		<div v-if="!collapsed && stats" class="grid grid-cols-1 gap-3 md:grid-cols-3">
			<!-- RAM -->
			<div class="flex flex-col gap-2 rounded-lg border border-divider bg-bg px-3 py-2.5">
				<div class="flex items-center justify-between gap-2">
					<span class="text-xs font-semibold uppercase tracking-wide text-secondary">RAM</span>
					<span
						class="rounded px-1.5 py-0.5 text-xs font-semibold"
						:class="
							stats.memory_usage_percent >= 95
								? 'bg-red/15 text-red'
								: stats.memory_usage_percent >= 85
									? 'bg-orange/15 text-orange'
									: 'bg-brand/15 text-brand'
						"
					>
						{{ stats.memory_usage_percent.toFixed(0) }}%
					</span>
				</div>

				<div class="flex items-baseline justify-between gap-2">
					<span class="text-base font-bold text-contrast">
						{{ formatMemory(stats.memory_rss_mb) }}
					</span>
					<span class="text-xs text-secondary">
						/ {{ formatMemory(stats.allocated_memory_mb) }}
					</span>
				</div>

				<div class="h-1.5 w-full overflow-hidden rounded-full bg-surface-4">
					<div
						class="h-full rounded-full transition-all duration-300"
						:class="
							stats.memory_usage_percent >= 95
								? 'bg-red'
								: stats.memory_usage_percent >= 85
									? 'bg-orange'
									: 'bg-brand'
						"
						:style="{ width: `${Math.min(100, Math.max(0, stats.memory_usage_percent))}%` }"
					/>
				</div>

				<svg
					viewBox="0 0 180 34"
					class="h-8 w-full overflow-visible"
					preserveAspectRatio="none"
					aria-hidden="true"
				>
					<path :d="ramAreaPath" :fill="ramStrokeColor" fill-opacity="0.16" />
					<path
						:d="ramLinePath"
						fill="none"
						:stroke="ramStrokeColor"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
					/>
				</svg>

				<div class="text-xs text-secondary">
					{{
						isRu
							? `Свободно в системе: ${formatMemory(stats.system_available_memory_mb)}`
							: `System free: ${formatMemory(stats.system_available_memory_mb)}`
					}}
				</div>
			</div>

			<!-- CPU -->
			<div class="flex flex-col gap-2 rounded-lg border border-divider bg-bg px-3 py-2.5">
				<div class="flex items-center justify-between gap-2">
					<span class="text-xs font-semibold uppercase tracking-wide text-secondary">CPU</span>
					<span class="rounded bg-surface-4 px-1.5 py-0.5 text-xs font-medium text-secondary">
						{{ stats.cpu_cores }} {{ isRu ? 'пот.' : 'cores' }}
					</span>
				</div>

				<div class="flex items-baseline justify-between gap-2">
					<span class="text-base font-bold text-contrast">
						{{ stats.cpu_percent.toFixed(1) }}%
					</span>
					<span class="text-xs text-secondary">
						{{ stats.cpu_raw_percent.toFixed(0) }}% {{ isRu ? 'суммарно' : 'total' }}
					</span>
				</div>

				<div class="h-1.5 w-full overflow-hidden rounded-full bg-surface-4">
					<div
						class="h-full rounded-full bg-blue transition-all duration-300"
						:style="{ width: `${Math.min(100, Math.max(0, stats.cpu_percent))}%` }"
					/>
				</div>

				<svg
					viewBox="0 0 180 34"
					class="h-8 w-full overflow-visible"
					preserveAspectRatio="none"
					aria-hidden="true"
				>
					<path :d="cpuAreaPath" fill="var(--color-blue)" fill-opacity="0.16" />
					<path
						:d="cpuLinePath"
						fill="none"
						stroke="var(--color-blue)"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
					/>
				</svg>

				<div class="text-xs text-secondary">
					{{
						isRu
							? `Виртуальная память: ${formatMemory(stats.memory_virtual_mb)}`
							: `Virtual memory: ${formatMemory(stats.memory_virtual_mb)}`
					}}
				</div>
			</div>

			<!-- JVM / GC -->
			<div class="flex flex-col gap-2 rounded-lg border border-divider bg-bg px-3 py-2.5">
				<div class="flex items-center justify-between gap-2">
					<span class="text-xs font-semibold uppercase tracking-wide text-secondary">
						{{ isRu ? 'JVM / GC' : 'JVM / GC' }}
					</span>
					<span class="rounded bg-surface-4 px-1.5 py-0.5 text-xs font-medium text-secondary">
						{{ stats.gc.gc_collector ?? 'JVM' }}
					</span>
				</div>

				<div class="grid grid-cols-2 gap-x-3 gap-y-1.5 text-xs">
					<div class="flex flex-col">
						<span class="text-secondary">{{ isRu ? 'Паузы GC' : 'GC pauses' }}</span>
						<span class="text-sm font-bold text-contrast">{{ stats.gc.gc_pause_count }}</span>
					</div>
					<div class="flex flex-col">
						<span class="text-secondary">{{ isRu ? 'Full GC' : 'Full GC' }}</span>
						<span
							class="text-sm font-bold"
							:class="stats.gc.full_gc_count > 0 ? 'text-orange' : 'text-contrast'"
						>
							{{ stats.gc.full_gc_count }}
						</span>
					</div>
					<div class="flex flex-col">
						<span class="text-secondary">{{ isRu ? 'Последняя пауза' : 'Last pause' }}</span>
						<span class="font-semibold text-contrast">
							{{
								stats.gc.last_gc_pause_ms != null
									? `${stats.gc.last_gc_pause_ms.toFixed(1)} ms`
									: '-'
							}}
						</span>
					</div>
					<div class="flex flex-col">
						<span class="text-secondary">{{ isRu ? 'Лаги / OOM' : 'Lag / OOM' }}</span>
						<span
							class="font-semibold"
							:class="stats.gc.oom_warning_count > 0 ? 'text-red' : 'text-contrast'"
						>
							{{ stats.gc.oom_warning_count }}
						</span>
					</div>
				</div>

				<div class="mt-auto text-xs text-secondary">
					{{
						stats.gc.gc_pause_count === 0
							? isRu
								? 'Подробные паузы GC видны при флаге -Xlog:gc'
								: 'Detailed GC pauses appear with -Xlog:gc JVM flag'
							: isRu
								? 'Сводка по последним 2000 строкам лога'
								: 'Parsed from the latest 2,000 log lines'
					}}
				</div>
			</div>
		</div>

		<div v-else-if="!collapsed" class="text-xs text-secondary">
			{{ isRu ? 'Загрузка метрик процесса...' : 'Collecting process metrics...' }}
		</div>
	</div>
</template>

<script setup lang="ts">
import { IssuesIcon } from '@modrinth/assets'
import { computed, onBeforeUnmount, ref, watch } from 'vue'

import { get_stats } from '@/helpers/process.js'
import i18n from '@/i18n.config'

interface GcLogSummary {
	gc_pause_count: number
	full_gc_count: number
	oom_warning_count: number
	last_gc_pause_ms: number | null
	gc_collector: string | null
}

interface ProcessInstanceStats {
	instance_id: string
	running: boolean
	process_count: number
	pids: number[]
	memory_rss_mb: number
	memory_virtual_mb: number
	allocated_memory_mb: number
	memory_usage_percent: number
	system_total_memory_mb: number
	system_available_memory_mb: number
	cpu_percent: number
	cpu_raw_percent: number
	cpu_cores: number
	uptime_secs: number
	high_memory_warning: boolean
	memory_warning_reason: string | null
	gc: GcLogSummary
}

const POLL_INTERVAL_MS = 2000
const MAX_HISTORY_SAMPLES = 30
const SPARK_WIDTH = 180
const SPARK_HEIGHT = 34

const props = defineProps<{
	instanceId: string
	playing: boolean
}>()

const isRu = computed(() => /^(ru|uk|be|kk)/i.test(i18n.global.locale.value))
const stats = ref<ProcessInstanceStats | null>(null)
const ramHistory = ref<number[]>([])
const cpuHistory = ref<number[]>([])
const collapsed = ref(false)

let pollTimer: ReturnType<typeof setInterval> | null = null
let inFlight = false
let unmounted = false

function formatMemory(mb: number): string {
	if (!Number.isFinite(mb) || mb < 0) return '0 MB'
	if (mb >= 1024) {
		return `${(mb / 1024).toFixed(2)} GB`
	}
	return `${Math.round(mb)} MB`
}

function formatUptime(totalSecs: number): string {
	const secs = Math.max(0, Math.floor(totalSecs))
	const h = Math.floor(secs / 3600)
	const m = Math.floor((secs % 3600) / 60)
	const s = secs % 60
	return [h, m, s].map((v) => String(v).padStart(2, '0')).join(':')
}

function buildLinePath(values: number[]): string {
	if (values.length === 0) return ''
	const clamped = values.map((v) => Math.min(100, Math.max(0, v)))
	if (clamped.length === 1) {
		const y = SPARK_HEIGHT - (clamped[0] / 100) * (SPARK_HEIGHT - 4) - 2
		return `M 0 ${y.toFixed(1)} L ${SPARK_WIDTH} ${y.toFixed(1)}`
	}
	const step = SPARK_WIDTH / (MAX_HISTORY_SAMPLES - 1)
	const startOffset = SPARK_WIDTH - step * (clamped.length - 1)
	return clamped
		.map((val, idx) => {
			const x = startOffset + idx * step
			const y = SPARK_HEIGHT - (val / 100) * (SPARK_HEIGHT - 4) - 2
			return `${idx === 0 ? 'M' : 'L'} ${x.toFixed(1)} ${y.toFixed(1)}`
		})
		.join(' ')
}

function buildAreaPath(values: number[]): string {
	if (values.length === 0) return ''
	const clamped = values.map((v) => Math.min(100, Math.max(0, v)))
	const line = buildLinePath(clamped)
	if (clamped.length === 1) {
		return `${line} L ${SPARK_WIDTH} ${SPARK_HEIGHT} L 0 ${SPARK_HEIGHT} Z`
	}
	const step = SPARK_WIDTH / (MAX_HISTORY_SAMPLES - 1)
	const startOffset = SPARK_WIDTH - step * (clamped.length - 1)
	return `${line} L ${SPARK_WIDTH} ${SPARK_HEIGHT} L ${startOffset.toFixed(1)} ${SPARK_HEIGHT} Z`
}

const ramLinePath = computed(() => buildLinePath(ramHistory.value))
const ramAreaPath = computed(() => buildAreaPath(ramHistory.value))
const cpuLinePath = computed(() => buildLinePath(cpuHistory.value))
const cpuAreaPath = computed(() => buildAreaPath(cpuHistory.value))

const ramStrokeColor = computed(() => {
	const pct = stats.value?.memory_usage_percent ?? 0
	if (pct >= 95) return 'var(--color-red)'
	if (pct >= 85) return 'var(--color-orange)'
	return 'var(--color-brand)'
})

const warningMessage = computed(() => {
	const reason = stats.value?.memory_warning_reason
	if (reason === 'oom_detected') {
		return isRu.value
			? 'В логе обнаружены признаки нехватки памяти (OutOfMemory / Allocation Stall / лаги тиков). Проверьте выделение RAM в настройках инстанса.'
			: 'Memory pressure warnings detected in logs (OutOfMemory / Allocation Stall / tick lag). Consider adjusting RAM in instance settings.'
	}
	if (reason === 'near_allocated_limit') {
		return isRu.value
			? 'Потребление RAM приблизилось к выделенному лимиту (85%+). Возможны фризы GC — рекомендуется увеличить лимит памяти.'
			: 'RAM usage is near the allocated limit (85%+). GC pauses may increase; consider raising the memory limit.'
	}
	if (reason === 'low_system_ram') {
		return isRu.value
			? 'В системе осталось менее 1 GB свободной оперативной памяти. Закройте лишние приложения или уменьшите лимит RAM инстанса.'
			: 'Less than 1 GB of free system RAM remains. Close background apps or lower the instance RAM limit.'
	}
	return ''
})

async function pollOnce() {
	if (inFlight || unmounted || !props.playing) return
	inFlight = true
	try {
		const data = (await get_stats(props.instanceId)) as ProcessInstanceStats
		if (unmounted || !props.playing) return
		stats.value = data
		ramHistory.value = [...ramHistory.value.slice(-(MAX_HISTORY_SAMPLES - 1)), data.memory_usage_percent]
		cpuHistory.value = [...cpuHistory.value.slice(-(MAX_HISTORY_SAMPLES - 1)), data.cpu_percent]
	} catch {
		// Best-effort live telemetry
	} finally {
		inFlight = false
	}
}

function stopPolling() {
	if (pollTimer !== null) {
		clearInterval(pollTimer)
		pollTimer = null
	}
}

function startPolling() {
	stopPolling()
	ramHistory.value = []
	cpuHistory.value = []
	stats.value = null
	void pollOnce()
	pollTimer = setInterval(() => {
		void pollOnce()
	}, POLL_INTERVAL_MS)
}

watch(
	() => [props.playing, props.instanceId] as const,
	([playing]) => {
		if (playing) {
			startPolling()
		} else {
			stopPolling()
			stats.value = null
			ramHistory.value = []
			cpuHistory.value = []
		}
	},
	{ immediate: true },
)

onBeforeUnmount(() => {
	unmounted = true
	stopPolling()
})
</script>
