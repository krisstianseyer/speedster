<script setup lang="ts">
import {
  ACCENT_OPTIONS,
  FONT_OPTIONS,
  FONT_SCALE_OPTIONS,
  MAX_HISTORY_LIMIT,
  MIN_HISTORY_LIMIT,
  MIN_INTERVAL_SECONDS,
  MIN_UPDATE_INTERVAL_SECONDS,
  REPO_LABEL,
  describeInterval,
  openKoFi,
  openRepo,
  type Settings,
  type ThemeMode,
} from "../lib/api";
import type { UpdateStatus } from "../lib/updater";
import IntervalInput from "./IntervalInput.vue";
import Toggle from "./Toggle.vue";

const props = defineProps<{
  settings: Settings;
  saving: boolean;
  version: string;
  updateStatus: UpdateStatus;
  updateVersion: string;
  updateProgress: number;
}>();

const emit = defineEmits<{
  close: [];
  update: [patch: Partial<Settings>];
  checkUpdate: [];
  installUpdate: [];
  restart: [];
}>();

const themes: { key: ThemeMode; label: string }[] = [
  { key: "light", label: "Light" },
  { key: "dark", label: "Dark" },
  { key: "system", label: "System" },
];

function onInterval(value: number): void {
  emit("update", { intervalSeconds: value });
}

function onUpdateInterval(value: number): void {
  emit("update", { updateIntervalSeconds: value });
}

function onHistory(event: Event): void {
  const raw = Number((event.target as HTMLInputElement).value);
  const value = Math.min(MAX_HISTORY_LIMIT, Math.max(MIN_HISTORY_LIMIT, Math.round(raw) || MIN_HISTORY_LIMIT));
  (event.target as HTMLInputElement).value = String(value);
  emit("update", { historyLimit: value });
}

function onFont(event: Event): void {
  emit("update", { fontFamily: (event.target as HTMLSelectElement).value });
}

function onZoom(event: Event): void {
  emit("update", { zoom: Number((event.target as HTMLInputElement).value) / 100 });
}

const updateLabel = (): string => {
  switch (props.updateStatus) {
    case "checking":
      return "Checking for updates…";
    case "current":
      return "You are on the latest version.";
    case "available":
      return `Version ${props.updateVersion} is available.`;
    case "downloading":
      return `Downloading version ${props.updateVersion}… ${props.updateProgress}%`;
    case "ready":
      return `Version ${props.updateVersion} is downloaded. Restart to apply it.`;
    case "error":
      return "Could not check for updates. Try again later.";
    default:
      return "Speedster checks GitHub Releases for new versions.";
  }
};

const busy = (): boolean =>
  props.updateStatus === "checking" || props.updateStatus === "downloading";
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
              :class="
                settings.accent === accent.value
                  ? 'ring-2 ring-accent ring-offset-2 ring-offset-panel'
                  : 'border-line'
              "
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
            <p class="text-[0.8rem] font-medium text-ink">Start on sign-in</p>
            <p class="mt-0.5 text-[0.7rem] leading-4 text-faint">
              Open Speedster automatically when you sign in to this device.
            </p>
          </div>
          <Toggle
            label="Start on sign-in"
            :checked="settings.autoStart"
            @change="(value) => emit('update', { autoStart: value })"
          />
        </div>
        <p v-if="settings.autoStart" class="mt-1.5 text-[0.66rem] leading-4 text-faint">
          Registered for your user account only; no administrator rights are needed.
        </p>
      </div>

      <div class="rounded-2xl border border-line px-3.5 py-3">
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <p class="text-[0.8rem] font-medium text-ink">Minimize to system tray</p>
            <p class="mt-0.5 text-[0.7rem] leading-4 text-faint">
              Closing the window hides Speedster to the system tray instead of quitting. Use the
              tray icon to reopen it or quit.
            </p>
          </div>
          <Toggle
            label="Minimize to system tray"
            :checked="settings.minimizeToTray"
            @change="(value) => emit('update', { minimizeToTray: value })"
          />
        </div>
        <p v-if="settings.minimizeToTray" class="mt-1.5 text-[0.66rem] leading-4 text-faint">
          Speedster keeps measuring on its schedule while hidden in the tray.
        </p>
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
          <span class="text-[0.77rem] text-muted">Every</span>
          <IntervalInput
            id="test-interval"
            :model-value="settings.intervalSeconds"
            :min="MIN_INTERVAL_SECONDS"
            :disabled="!settings.autoTest"
            @update:model-value="onInterval"
          />
        </div>

        <p
          v-if="settings.autoTest"
          class="mt-1.5 text-[0.66rem] leading-4 text-faint"
        >
          Runs {{ describeInterval(settings.intervalSeconds) }} apart. The shortest allowed gap is
          one minute to avoid abusing the free test servers; a full test can transfer up to about
          420 MB.
        </p>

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
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <p class="text-[0.8rem] font-medium text-ink">History size</p>
            <p class="mt-0.5 text-[0.7rem] leading-4 text-faint">
              Keep the most recent results on this device. Older ones are dropped.
            </p>
          </div>
          <div class="flex items-center gap-1.5">
            <input
              :value="settings.historyLimit"
              type="number"
              :min="MIN_HISTORY_LIMIT"
              :max="MAX_HISTORY_LIMIT"
              aria-label="Number of results to keep"
              class="h-7 w-16 rounded-lg border border-line bg-panel px-1.5 text-right text-[0.74rem] tabnum text-ink"
              @change="onHistory"
            />
            <span class="text-[0.7rem] text-faint">results</span>
          </div>
        </div>
        <p class="mt-1.5 text-[0.66rem] text-faint">
          From {{ MIN_HISTORY_LIMIT }} to {{ MAX_HISTORY_LIMIT }} results.
        </p>
      </div>

      <div class="rounded-2xl border border-line px-3.5 py-3">
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <p class="text-[0.8rem] font-medium text-ink">Auto-update</p>
            <p class="mt-0.5 text-[0.7rem] leading-4 text-faint">
              Check GitHub Releases for a newer Speedster and install it in the background.
            </p>
          </div>
          <Toggle
            label="Auto-update"
            :checked="settings.autoUpdate"
            @change="(value) => emit('update', { autoUpdate: value })"
          />
        </div>

        <div
          class="mt-2.5 flex items-center justify-between gap-3 border-t border-line pt-2.5 transition-opacity duration-150"
          :class="{ 'opacity-45': !settings.autoUpdate }"
        >
          <span class="text-[0.77rem] text-muted">Check every</span>
          <IntervalInput
            id="update-interval"
            :model-value="settings.updateIntervalSeconds"
            :min="MIN_UPDATE_INTERVAL_SECONDS"
            :disabled="!settings.autoUpdate"
            @update:model-value="onUpdateInterval"
          />
        </div>

        <div class="mt-2.5 flex items-center justify-between gap-3 border-t border-line pt-2.5">
          <p class="min-w-0 flex-1 text-[0.68rem] leading-4 text-faint">{{ updateLabel() }}</p>
          <button
            v-if="updateStatus === 'available'"
            type="button"
            class="h-7 rounded-lg bg-accent px-2.5 text-[0.72rem] font-medium text-accent-ink transition-opacity duration-100 hover:opacity-90"
            @click="emit('installUpdate')"
          >
            Install
          </button>
          <button
            v-else-if="updateStatus === 'ready'"
            type="button"
            class="h-7 rounded-lg bg-accent px-2.5 text-[0.72rem] font-medium text-accent-ink transition-opacity duration-100 hover:opacity-90"
            @click="emit('restart')"
          >
            Restart
          </button>
          <button
            v-else
            type="button"
            :disabled="busy()"
            class="h-7 rounded-lg border border-line px-2.5 text-[0.72rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink disabled:opacity-50"
            @click="emit('checkUpdate')"
          >
            Check now
          </button>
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
        <div class="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1">
          <button
            type="button"
            class="truncate text-left text-[0.66rem] text-faint transition-colors duration-100 hover:text-accent"
            @click="openRepo"
          >
            {{ REPO_LABEL }}
          </button>
          <button
            type="button"
            class="text-[0.68rem] font-medium text-[#e11d48] transition-colors duration-100 hover:text-[#be123c]"
            title="Support development on Ko-fi"
            @click="openKoFi"
          >
            ❤️ Give Back
          </button>
        </div>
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
