<script setup lang="ts">
import { computed } from "vue";

const props = withDefaults(
  defineProps<{
    value: number;
    scale?: number;
    direction?: "Download" | "Upload";
    active?: boolean;
    fraction?: number;
  }>(),
  { scale: 500, direction: "Download", active: false, fraction: 0 },
);

const emit = defineEmits<{ start: [] }>();

const SIZE = 216;
const CX = 108;
const CY = 108;
const RADIUS = 86;
const START = 135;
const SWEEP = 270;

function polar(angle: number, radius = RADIUS) {
  const radians = (angle * Math.PI) / 180;
  return {
    x: CX + radius * Math.cos(radians),
    y: CY + radius * Math.sin(radians),
  };
}

function arcPath(from: number, to: number, radius = RADIUS): string {
  const start = polar(from, radius);
  const end = polar(to, radius);
  const large = to - from > 180 ? 1 : 0;
  return `M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${radius} ${radius} 0 ${large} 1 ${end.x.toFixed(2)} ${end.y.toFixed(2)}`;
}

/// The arc is drawn once and revealed with a dash offset, so no geometry is
/// ever recomputed. Rebuilding the path with a CSS `d` transition snapped
/// whenever the sweep crossed 180 degrees.
const trackPath = arcPath(START, START + SWEEP);

const percent = computed(() => {
  const ratio = props.scale > 0 ? props.value / props.scale : 0;
  return Math.min(100, Math.max(0, ratio * 100));
});

// A gap far longer than the path means the dash pattern never repeats, so a
// zero-length dash cannot paint a second dot at the end of the arc.
const valueStyle = computed(() => ({
  strokeDasharray: `${percent.value.toFixed(2)} 1000`,
  transition: "stroke-dasharray 280ms cubic-bezier(0.22, 1, 0.36, 1)",
}));

const showValue = computed(() => percent.value >= 0.5);

function tickLabel(raw: number): string {
  if (raw >= 1000) {
    const value = raw / 1000;
    return `${Number.isInteger(value) ? value : value.toFixed(1)}G`;
  }
  return `${Math.round(raw)}`;
}

const ticks = computed(() =>
  [0, 0.5, 1].map((ratio) => {
    const point = polar(START + SWEEP * ratio, RADIUS + 16);
    return { ...point, label: tickLabel(props.scale * ratio) };
  }),
);

const display = computed(() => {
  const value = props.value;
  if (value >= 1000) return { number: (value / 1000).toFixed(2), unit: "Gbps" };
  if (value >= 100) return { number: value.toFixed(0), unit: "Mbps" };
  return { number: value.toFixed(1), unit: "Mbps" };
});
</script>

<template>
  <button
    type="button"
    class="group relative grid place-items-center rounded-full transition-opacity duration-150 focus-visible:outline-none"
    :aria-label="active ? 'Speed test in progress' : 'Start speed test'"
    :disabled="active"
    @click="emit('start')"
  >
    <svg :viewBox="`0 0 ${SIZE} ${SIZE}`" class="h-[15rem] w-[15rem]">
      <path
        :d="trackPath"
        pathLength="100"
        fill="none"
        stroke="var(--line)"
        stroke-width="9"
        stroke-linecap="round"
        stroke-dasharray="100 100"
      />
      <path
        :d="trackPath"
        pathLength="100"
        fill="none"
        stroke="var(--accent)"
        stroke-width="9"
        stroke-linecap="round"
        :style="valueStyle"
        class="transition-opacity duration-200"
        :class="showValue ? 'opacity-100' : 'opacity-0'"
      />
      <text
        v-for="tick in ticks"
        :key="`${tick.label}-${tick.x}`"
        :x="tick.x"
        :y="tick.y"
        text-anchor="middle"
        dominant-baseline="middle"
        fill="var(--faint)"
        font-size="9.5"
        letter-spacing="0.02em"
      >
        {{ tick.label }}
      </text>
    </svg>

    <div class="pointer-events-none absolute inset-0 grid place-items-center">
      <div class="flex flex-col items-center">
        <span class="text-[0.62rem] font-medium uppercase tracking-[0.16em] text-faint">{{
          direction
        }}</span>
        <span class="mt-1.5 flex items-baseline gap-1 tabnum">
          <span class="text-[2.35rem] font-semibold leading-none tracking-[-0.03em] text-ink">{{
            display.number
          }}</span>
          <span class="text-[0.72rem] font-medium text-muted">{{ display.unit }}</span>
        </span>
        <span
          v-if="!active"
          class="mt-2 inline-flex items-center gap-1 rounded-full border border-line px-2 py-[3px] text-[0.6rem] font-medium text-muted transition-colors duration-150 group-hover:border-accent-line group-hover:bg-accent-soft group-hover:text-accent"
        >
          <svg
            viewBox="0 0 24 24"
            class="h-2.5 w-2.5"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M8 5.5v13l11-6.5z" fill="currentColor" stroke="none" />
          </svg>
          Run
        </span>
        <span v-else class="mt-2 text-[0.6rem] tabnum text-faint">
          {{ Math.round(fraction * 100) }}%
        </span>
      </div>
    </div>
  </button>
</template>
