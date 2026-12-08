<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import {
  formatMs,
  formatSpeed,
  relativeTime,
  speedUnit,
  type SpeedResult,
} from "../lib/api";

const props = defineProps<{
  history: SpeedResult[];
  hiddenAutoCount: number;
  copiedId: string | null;
  confirmingClear: boolean;
}>();

const emit = defineEmits<{
  copy: [result: SpeedResult];
  clear: [];
  test: [];
}>();

const now = ref(Date.now());
let tick: number | undefined;

onMounted(() => {
  tick = window.setInterval(() => (now.value = Date.now()), 30_000);
});

onUnmounted(() => window.clearInterval(tick));

const items = computed(() => props.history);

function ago(iso: string): string {
  void now.value;
  return relativeTime(iso);
}
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <div class="flex items-center justify-between">
      <div class="flex items-center gap-2.5">
        <span class="text-[0.65rem] font-medium uppercase tracking-[0.14em] text-faint"
          >History</span
        >
        <span
          v-if="history.length"
          class="rounded-full bg-fill px-1.5 py-px text-[0.62rem] font-medium tabnum text-muted"
          >{{ history.length }}</span
        >
      </div>
      <button
        v-if="history.length"
        type="button"
        :aria-label="confirmingClear ? 'Confirm clear history' : 'Clear history'"
        :title="confirmingClear ? 'Click again to clear' : 'Clear history'"
        class="flex h-6 items-center justify-center rounded-md text-[0.66rem] font-medium transition-colors duration-100"
        :class="
          confirmingClear
            ? 'bg-accent-soft px-2 text-danger'
            : 'w-6 text-faint hover:bg-fill hover:text-ink'
        "
        @click="emit('clear')"
      >
        <span v-if="confirmingClear">Clear?</span>
        <svg
          v-else
          viewBox="0 0 24 24"
          class="h-3.5 w-3.5"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M4 7h16M9 7V5.2A1.2 1.2 0 0 1 10.2 4h3.6A1.2 1.2 0 0 1 15 5.2V7" />
          <path d="M6.4 7l.8 12.1A1.9 1.9 0 0 0 9.1 21h5.8a1.9 1.9 0 0 0 1.9-1.9L17.6 7" />
        </svg>
      </button>
    </div>

    <div v-if="items.length" class="scroll-fade mt-2 min-h-0 flex-1 overflow-y-auto pr-1">
      <div class="grid grid-cols-[1fr_1fr_10.5rem] items-center gap-2 border-b border-line px-2 pb-1.5">
        <span class="text-[0.6rem] font-medium uppercase tracking-[0.1em] text-faint">Down</span>
        <span class="text-[0.6rem] font-medium uppercase tracking-[0.1em] text-faint">Up</span>
        <span class="text-right text-[0.6rem] font-medium uppercase tracking-[0.1em] text-faint"
          >Latency</span
        >
      </div>

      <button
        v-for="entry in items"
        :key="entry.id"
        type="button"
        class="group grid w-full grid-cols-[1fr_1fr_10.5rem] items-center gap-2 border-b border-line/70 px-2 py-2 text-left transition-colors duration-100 hover:bg-fill/70"
        :title="`Copy ${formatSpeed(entry.downloadMbps)} down / ${formatSpeed(entry.uploadMbps)} up`"
        @click="emit('copy', entry)"
      >
        <span class="flex min-w-0 items-baseline gap-1 tabnum">
          <span class="text-[0.78rem] font-medium text-ink">{{
            formatSpeed(entry.downloadMbps)
          }}</span>
          <span class="text-[0.6rem] text-faint">{{ speedUnit(entry.downloadMbps) }}</span>
        </span>
        <span class="flex min-w-0 items-baseline gap-1 tabnum">
          <span class="text-[0.78rem] font-medium text-muted">{{
            formatSpeed(entry.uploadMbps)
          }}</span>
          <span class="text-[0.6rem] text-faint">{{ speedUnit(entry.uploadMbps) }}</span>
        </span>
        <span class="flex items-center justify-end gap-2">
          <span
            v-if="entry.auto"
            class="rounded-[4px] border border-line px-1 py-px text-[0.55rem] font-medium uppercase tracking-[0.06em] text-faint"
            >Auto</span
          >
          <span
            v-if="copiedId === entry.id"
            class="text-[0.64rem] font-medium text-positive"
            >Copied</span
          >
          <span v-else class="text-right text-[0.66rem] tabnum text-faint">
            {{ formatMs(entry.pingMs) }} ms
            <span class="text-line">·</span>
            {{ ago(entry.testedAt) }}
          </span>
        </span>
      </button>
    </div>

    <div
      v-else
      class="flex min-h-0 flex-1 flex-col items-center justify-center pb-4 text-center"
    >
      <div class="mb-2.5 grid h-10 w-10 place-items-center rounded-full border border-line">
        <svg
          viewBox="0 0 24 24"
          class="h-5 w-5 text-faint"
          fill="none"
          stroke="currentColor"
          stroke-width="1.3"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M4 17l4.5-5 3.5 3 3-4.5L20 7" />
          <path d="M4 21h16" />
        </svg>
      </div>
      <p class="text-[0.8rem] font-medium text-muted">
        {{ hiddenAutoCount ? "Automatic tests hidden" : "No tests yet" }}
      </p>
      <p class="mt-0.5 max-w-[15rem] text-[0.72rem] leading-4 text-faint">
        {{
          hiddenAutoCount
            ? "Turn on automatic results in Settings to list them here."
            : "Every result is stored on this device."
        }}
      </p>
      <button
        type="button"
        class="mt-3 rounded-xl border border-line bg-panel px-3.5 py-1.5 text-[0.76rem] font-medium text-ink transition-colors duration-100 hover:border-accent-line hover:bg-accent-soft"
        @click="emit('test')"
      >
        Run a test
      </button>
    </div>
  </section>
</template>
