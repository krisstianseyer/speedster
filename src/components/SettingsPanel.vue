<script setup lang="ts">
import {
  ACCENT_OPTIONS,
  FONT_OPTIONS,
  FONT_SCALE_OPTIONS,
  INTERVAL_OPTIONS,
  REPO_LABEL,
  openRepo,
  type Settings,
  type ThemeMode,
} from "../lib/api";
import Toggle from "./Toggle.vue";

defineProps<{
  settings: Settings;
  saving: boolean;
  version: string;
}>();

const emit = defineEmits<{
  close: [];
  update: [patch: Partial<Settings>];
}>();

const themes: { key: ThemeMode; label: string }[] = [
  { key: "light", label: "Light" },
  { key: "dark", label: "Dark" },
  { key: "system", label: "System" },
];

function intervalLabel(value: number): string {
  if (value === 60) return "60 minutes";
  if (value === 120) return "2 hours";
  return `${value} minutes`;
}

function onInterval(event: Event): void {
  emit("update", { intervalMinutes: Number((event.target as HTMLSelectElement).value) });
}

function onFont(event: Event): void {
  emit("update", { fontFamily: (event.target as HTMLSelectElement).value });
}

function onZoom(event: Event): void {
  emit("update", { zoom: Number((event.target as HTMLInputElement).value) / 100 });
}
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <div class="flex items-center justify-between gap-3">
      <div class="flex items-center gap-2">
        <span class="text-[0.66rem] font-medium uppercase tracking-[0.14em] text-faint"
          >Settings</span
        >
        <span
          class="rounded-full bg-fill px-1.5 py-px text-[0.62rem] font-medium text-muted"
          >Preferences</span
        >
      </div>
      <button
        type="button"
        aria-label="Close settings"
        title="Close settings"
        class="grid h-7 w-7 place-items-center rounded-lg text-faint transition-colors duration-100 hover:bg-fill hover:text-ink"
        @click="emit('close')"
      >
        <svg
          viewBox="0 0 24 24"
          class="h-3.5 w-3.5"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
        >
          <path d="M6 6l12 12M18 6L6 18" />
        </svg>
      </button>
    </div>

    <div class="mt-3 min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
      <div class="rounded-2xl border border-line px-3.5 py-3">
        <p class="text-[0.66rem] font-medium uppercase tracking-[0.12em] text-faint">Appearance</p>

        <div class="mt-2.5 flex items-center justify-between gap-3">
          <span class="text-[0.8rem] text-ink">Theme</span>
          <div class="flex rounded-lg bg-fill p-0.5">
            <button
              v-for="theme in themes"
              :key="theme.key"
              type="button"
              class="rounded-[0.4rem] px-2.5 py-1 text-[0.72rem] font-medium transition-colors duration-100"
              :class="
                settings.theme === theme.key
                  ? 'bg-panel text-ink shadow-sm'
                  : 'text-faint hover:text-ink'
              "
              @click="emit('update', { theme: theme.key })"
            >
              {{ theme.label }}
            </button>
          </div>
        </div>

        <div class="mt-2.5 flex items-center justify-between gap-3 border-t border-line pt-2.5">
          <span class="text-[0.8rem] text-ink">Accent</span>
          <div class="flex items-center gap-1.5">
            <button
              v-for="accent in ACCENT_OPTIONS"
              :key="accent.label"
              type="button"
              :aria-label="accent.label"
              :title="accent.label"
              class="h-5 w-5 rounded-full border transition-transform duration-100 hover:scale-110"
              :class="settings.accent === accent.value ? 'ring-2 ring-accent ring-offset-2 ring-offset-panel' : 'border-line'"
              :style="{
                background: accent.value || 'linear-gradient(135deg,#0f1117 50%,#ecedef 50%)',
              }"
              @click="emit('update', { accent: accent.value })"
            />
          </div>
        </div>

        <div class="mt-2.5 flex items-center justify-between gap-3 border-t border-line pt-2.5">
          <label for="font-family" class="text-[0.8rem] text-ink">Font</label>
          <select
            id="font-family"
            :value="settings.fontFamily"
            class="h-7 max-w-[11rem] rounded-lg border border-line bg-panel px-2 pr-6 text-[0.74rem] text-ink"
            @change="onFont"
          >
            <option v-for="font in FONT_OPTIONS" :key="font" :value="font">{{ font }}</option>
          </select>
        </div>

        <div class="mt-2.5 flex items-center justify-between gap-3 border-t border-line pt-2.5">
          <span class="text-[0.8rem] text-ink">Text size</span>
          <div class="flex rounded-lg bg-fill p-0.5">
            <button
              v-for="size in FONT_SCALE_OPTIONS"
              :key="size.label"
              type="button"
              class="rounded-[0.4rem] px-2 py-1 text-[0.7rem] font-medium transition-colors duration-100"
              :class="
                settings.fontScale === size.value
                  ? 'bg-panel text-ink shadow-sm'
                  : 'text-faint hover:text-ink'
              "
              @click="emit('update', { fontScale: size.value })"
            >
              {{ size.label }}
            </button>
          </div>
        </div>
      </div>

      <div class="rounded-2xl border border-line px-3.5 py-3">
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <p class="text-[0.8rem] font-medium text-ink">Test automatically</p>
            <p class="mt-0.5 text-[0.7rem] leading-4 text-faint">
              Run a speed test on a schedule while Speedster is open.
            </p>
          </div>
          <Toggle
            label="Test automatically"
            :checked="settings.autoTest"
            @change="(value) => emit('update', { autoTest: value })"
          />
        </div>

        <div
          class="mt-2.5 flex items-center justify-between gap-3 border-t border-line pt-2.5 transition-opacity duration-150"
          :class="{ 'opacity-45': !settings.autoTest }"
        >
          <label for="auto-interval" class="text-[0.77rem] text-muted">Every</label>
          <select
            id="auto-interval"
            :value="settings.intervalMinutes"
            :disabled="!settings.autoTest"
            class="h-7 rounded-lg border border-line bg-panel px-2 pr-6 text-[0.74rem] text-ink disabled:bg-fill disabled:text-faint"
            @change="onInterval"
          >
            <option v-for="minutes in INTERVAL_OPTIONS" :key="minutes" :value="minutes">
              {{ intervalLabel(minutes) }}
            </option>
          </select>
        </div>

        <div class="mt-2.5 flex items-start justify-between gap-3 border-t border-line pt-2.5">
          <div class="min-w-0">
            <p class="text-[0.8rem] font-medium text-ink">Show automatic results</p>
            <p class="mt-0.5 text-[0.7rem] leading-4 text-faint">
              List scheduled tests in the history panel.
            </p>
          </div>
          <Toggle
            label="Show automatic results"
            :checked="settings.showAutoTests"
            @change="(value) => emit('update', { showAutoTests: value })"
          />
        </div>
      </div>

      <div class="rounded-2xl border border-line px-3.5 py-3">
        <div class="flex items-center justify-between gap-3">
          <span class="text-[0.8rem] text-ink">Zoom</span>
          <div class="flex items-center gap-2">
            <span class="w-10 text-right text-[0.72rem] tabnum text-muted"
              >{{ Math.round(settings.zoom * 100) }}%</span
            >
            <button
              type="button"
              class="h-6 rounded-md border border-line px-2 text-[0.66rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
              @click="emit('update', { zoom: 1 })"
            >
              Reset
            </button>
          </div>
        </div>
        <input
          type="range"
          min="80"
          max="180"
          step="5"
          :value="Math.round(settings.zoom * 100)"
          aria-label="Interface zoom"
          class="mt-2 w-full accent-[var(--accent)]"
          @input="onZoom"
        />
        <p class="text-[0.66rem] text-faint">Ctrl + mouse wheel zooms the interface at any time.</p>
      </div>

      <div class="rounded-2xl border border-line px-3.5 py-3">
        <div class="flex items-center justify-between gap-3">
          <span class="text-[0.8rem] text-ink">Speedster</span>
          <span class="text-[0.7rem] tabnum text-faint">v{{ version }}</span>
        </div>
        <p class="mt-1 text-[0.68rem] leading-4 text-faint">
          Tests use free public servers. Only test traffic leaves this device; results stay local.
        </p>
        <button
          type="button"
          class="mt-1.5 truncate text-left text-[0.66rem] text-faint transition-colors duration-100 hover:text-accent"
          @click="openRepo"
        >
          {{ REPO_LABEL }}
        </button>
      </div>
    </div>

    <div class="mt-auto flex items-center justify-between border-t border-line pt-2.5">
      <span class="inline-flex items-center gap-1 text-[0.64rem] text-faint">
        <svg
          viewBox="0 0 24 24"
          class="h-3 w-3 text-muted"
          fill="none"
          stroke="currentColor"
          stroke-width="1.4"
          stroke-linecap="round"
        >
          <rect x="4.5" y="10.5" width="15" height="10" rx="2.2" />
          <path d="M8 10.5V8a4 4 0 0 1 8 0v2.5" />
        </svg>
        {{ saving ? "Saving…" : "Saved on this device" }}
      </span>
      <button
        type="button"
        class="h-7 rounded-lg bg-accent px-3 text-[0.74rem] font-medium text-accent-ink transition-opacity duration-100 hover:opacity-90"
        @click="emit('close')"
      >
        Done
      </button>
    </div>
  </section>
</template>
