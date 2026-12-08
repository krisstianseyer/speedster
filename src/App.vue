<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { PhysicalPosition, PhysicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import TitleBar from "./components/TitleBar.vue";
import GaugeArc from "./components/GaugeArc.vue";
import HistoryList from "./components/HistoryList.vue";
import SettingsPanel from "./components/SettingsPanel.vue";
import {
  AUTO_EVENT,
  clearHistory,
  DEFAULT_SETTINGS,
  formatMs,
  formatSpeed,
  getWindowState,
  isTauri,
  loadHistory,
  loadSettings,
  onProgress,
  recordPreview,
  relativeTime,
  runPreviewTest,
  runSpeedTest,
  saveSettings,
  speedUnit,
  summaryLine,
  type ProgressEvent,
  type Settings,
  type SpeedResult,
} from "./lib/api";
import { applyAppearance, clampZoom, watchSystemTheme } from "./lib/theme";
import {
  checkForUpdate,
  installUpdate,
  restartApp,
  type UpdateStatus,
} from "./lib/updater";

type Phase = ProgressEvent["phase"] | "idle";

const PHASE_LABELS: Record<Phase, string> = {
  idle: "Ready",
  connect: "Contacting server",
  ping: "Measuring latency",
  download: "Testing download",
  upload: "Testing upload",
  done: "Finishing",
};

const result = ref<SpeedResult | null>(null);
const history = ref<SpeedResult[]>([]);
const settings = ref<Settings>({ ...DEFAULT_SETTINGS });
const settingsOpen = ref(false);
const savingSettings = ref(false);
const testing = ref(false);
const phase = ref<Phase>("idle");
const liveMbps = ref(0);
const fraction = ref(0);
const error = ref<string | null>(null);
const notice = ref<string | null>(null);
const copiedMain = ref(false);
const copiedId = ref<string | null>(null);
const confirmingClear = ref(false);
const updateStatus = ref<UpdateStatus>("idle");
const updateVersion = ref("");
const updateProgress = ref(0);

const win = isTauri ? getCurrentWindow() : null;
const appVersion = __APP_VERSION__;

let copyTimer: number | undefined;
let clearTimer: number | undefined;
let noticeTimer: number | undefined;
let updateTimer: number | undefined;
let saveToken = 0;
let unlistenProgress: UnlistenFn | null = null;
let unlistenAuto: UnlistenFn | null = null;
let stopThemeWatch: (() => void) | null = null;
let shown = false;

const visibleHistory = computed(() =>
  settings.value.showAutoTests ? history.value : history.value.filter((entry) => !entry.auto),
);

const hiddenAutoCount = computed(() => history.value.length - visibleHistory.value.length);

const gaugeValue = computed(() => {
  if (testing.value) return liveMbps.value;
  return result.value?.downloadMbps ?? 0;
});

const SCALE_STEPS = [10, 20, 30, 50, 100, 200, 300, 500, 1000, 2000, 3000, 5000, 10000, 25000];

function niceScale(value: number): number {
  return SCALE_STEPS.find((step) => step >= value) ?? SCALE_STEPS[SCALE_STEPS.length - 1];
}

/// Chosen once per phase from the previous result, so the dial never rescales
/// mid-measurement. A sustained overshoot may grow it once per phase.
const gaugeScale = ref(500);
let overScaleHits = 0;
let growthAllowed = true;

function scaleFor(download: boolean): number {
  const base = download ? result.value?.downloadMbps : result.value?.uploadMbps;
  if (!base || !Number.isFinite(base) || base <= 0) return download ? 100 : 50;
  return niceScale(base * 1.2);
}

watch(liveMbps, (value) => {
  if (!testing.value || !growthAllowed) return;
  if (value > gaugeScale.value * 1.12) {
    overScaleHits += 1;
    if (overScaleHits >= 3) {
      gaugeScale.value = niceScale(value * 1.3);
      growthAllowed = false;
      overScaleHits = 0;
    }
  } else {
    overScaleHits = 0;
  }
});

watch(phase, (value) => {
  if (value === "connect" || value === "upload") {
    overScaleHits = 0;
    growthAllowed = true;
    gaugeScale.value = scaleFor(value === "connect");
  }
  if (value === "done") {
    const download = result.value?.downloadMbps ?? 0;
    if (download > 0) gaugeScale.value = niceScale(download);
  }
});

const statusLabel = computed(() => {
  if (error.value) return "Failed";
  if (testing.value) return PHASE_LABELS[phase.value];
  if (result.value) return "Connected";
  return "Ready";
});

const gaugeCaption = computed(() => {
  if (testing.value) return PHASE_LABELS[phase.value];
  if (result.value) return `Last test ${relativeTime(result.value.testedAt)}`;
  return "Click the dial to measure";
});

const subtitle = computed(() => {
  if (testing.value) return "Measuring against the closest free test server.";
  if (result.value) {
    return `${result.value.provider} · ${result.value.server} · ${relativeTime(result.value.testedAt)}`;
  }
  return "Download, upload, latency and jitter in about twenty seconds.";
});

const tiles = computed(() => {
  const current = result.value;
  const downloading = testing.value && phase.value === "download";
  return [
    {
      key: "download" as const,
      label: "Download",
      value: downloading ? formatSpeed(liveMbps.value) : current ? formatSpeed(current.downloadMbps) : "—",
      unit: downloading ? speedUnit(liveMbps.value) : current ? speedUnit(current.downloadMbps) : "Mbps",
    },
    {
      key: "upload" as const,
      label: "Upload",
      value: current ? formatSpeed(current.uploadMbps) : "—",
      unit: current ? speedUnit(current.uploadMbps) : "Mbps",
    },
    { key: "ping" as const, label: "Ping", value: current ? formatMs(current.pingMs) : "—", unit: "ms" },
    {
      key: "jitter" as const,
      label: "Jitter",
      value: current ? formatMs(current.jitterMs) : "—",
      unit: "ms",
    },
  ];
});

const progressPercent = computed(() => Math.round(fraction.value * 100));

function prettyError(message: unknown): string {
  const text = String(message ?? "Something went wrong.").replace(/^Error:\s*/, "");
  const [first] = text.split("\n");
  return first || "The speed test could not be completed.";
}

function applyProgress(event: ProgressEvent): void {
  liveMbps.value = event.mbps;
  fraction.value = event.fraction;
  phase.value = event.phase;
}

async function reloadHistory(): Promise<void> {
  try {
    history.value = await loadHistory();
  } catch {
    /* keep the current list if the state file cannot be read */
  }
}

async function refreshSettings(): Promise<void> {
  try {
    settings.value = await loadSettings();
    await applyAppearance(settings.value);
  } catch {
    /* keep defaults */
  }
}

async function start(): Promise<void> {
  if (testing.value) return;

  testing.value = true;
  error.value = null;
  notice.value = null;
  phase.value = "connect";
  liveMbps.value = 0;
  fraction.value = 0;

  try {
    let value: SpeedResult;
    if (isTauri) {
      value = await runSpeedTest();
    } else {
      value = await runPreviewTest(applyProgress);
      await recordPreview(value);
    }
    result.value = value;
    phase.value = "done";
    liveMbps.value = value.downloadMbps;
    fraction.value = 1;
    await reloadHistory();
  } catch (err) {
    error.value = prettyError(err);
    phase.value = "idle";
  } finally {
    testing.value = false;
  }
}

async function onAutoTest(value: SpeedResult): Promise<void> {
  result.value = value;
  phase.value = "done";
  liveMbps.value = value.downloadMbps;
  error.value = null;
  await reloadHistory();
  notice.value = `Automatic test finished — ${summaryLine(value)}`;
  window.clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(() => (notice.value = null), 10_000);
}

async function copy(text: string): Promise<boolean> {
  try {
    if (isTauri) {
      await writeText(text);
    } else {
      await navigator.clipboard.writeText(text);
    }
    return true;
  } catch {
    return false;
  }
}

async function copySummary(): Promise<void> {
  if (!result.value) return;
  const text = `${summaryLine(result.value)} · ${result.value.server} (${result.value.provider})`;
  if (!(await copy(text))) return;
  copiedMain.value = true;
  window.clearTimeout(copyTimer);
  copyTimer = window.setTimeout(() => (copiedMain.value = false), 1600);
}

async function copyEntry(entry: SpeedResult): Promise<void> {
  const text = `${summaryLine(entry)} · ${entry.server} (${entry.provider})`;
  if (!(await copy(text))) return;
  copiedId.value = entry.id;
  window.clearTimeout(copyTimer);
  copyTimer = window.setTimeout(() => (copiedId.value = null), 1600);
}

async function copyIp(): Promise<void> {
  if (!result.value?.wanIp) return;
  if (!(await copy(result.value.wanIp))) return;
  copiedMain.value = true;
  window.clearTimeout(copyTimer);
  copyTimer = window.setTimeout(() => (copiedMain.value = false), 1600);
}

function askClear(): void {
  if (confirmingClear.value) {
    void clearAll();
    return;
  }
  confirmingClear.value = true;
  window.clearTimeout(clearTimer);
  clearTimer = window.setTimeout(() => (confirmingClear.value = false), 2600);
}

async function clearAll(): Promise<void> {
  confirmingClear.value = false;
  window.clearTimeout(clearTimer);
  try {
    await clearHistory();
    history.value = [];
  } catch {
    /* keep the list if the state file cannot be written */
  }
}

function openSettings(): void {
  settingsOpen.value = true;
}

function closeSettings(): void {
  settingsOpen.value = false;
}

async function updateSettings(patch: Partial<Settings>): Promise<void> {
  const next = { ...settings.value, ...patch };
  settings.value = next;
  void applyAppearance(next);

  const token = ++saveToken;
  savingSettings.value = true;
  try {
    const saved = await saveSettings(next);
    if (token === saveToken) {
      settings.value = saved;
      await reloadHistory();
      scheduleUpdateChecks();
    }
  } catch {
    if (token === saveToken) await refreshSettings();
  } finally {
    if (token === saveToken) savingSettings.value = false;
  }
}

function scheduleUpdateChecks(): void {
  window.clearTimeout(updateTimer);
  if (!isTauri || !settings.value.autoUpdate) return;
  const delay = Math.max(60, settings.value.updateIntervalSeconds) * 1000;
  updateTimer = window.setTimeout(async () => {
    await checkUpdates(false);
    scheduleUpdateChecks();
  }, delay);
}

async function checkUpdates(manual: boolean): Promise<void> {
  if (!isTauri) {
    updateStatus.value = manual ? "current" : "idle";
    return;
  }
  if (updateStatus.value === "checking" || updateStatus.value === "downloading") return;

  updateStatus.value = "checking";
  try {
    const version = await checkForUpdate();
    if (version) {
      updateVersion.value = version;
      updateStatus.value = "available";
      notice.value = `Speedster ${version} is available in Settings → Auto-update.`;
    } else {
      updateStatus.value = "current";
    }
  } catch {
    updateStatus.value = manual ? "error" : "idle";
  }
}

async function installUpdateNow(): Promise<void> {
  if (updateStatus.value !== "available") return;
  updateStatus.value = "downloading";
  updateProgress.value = 0;
  try {
    await installUpdate((percent) => {
      updateProgress.value = percent;
    });
    updateStatus.value = "ready";
    notice.value = `Speedster ${updateVersion.value} is ready. Restart to finish updating.`;
  } catch {
    updateStatus.value = "error";
  }
}

async function restartNow(): Promise<void> {
  try {
    await restartApp();
  } catch {
    /* the update is applied on the next launch anyway */
  }
}

function onWheel(event: WheelEvent): void {
  if (!event.ctrlKey && !event.metaKey) return;
  event.preventDefault();
  const next = clampZoom(settings.value.zoom + (event.deltaY > 0 ? -0.05 : 0.05));
  if (next !== settings.value.zoom) void updateSettings({ zoom: next });
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape" && settingsOpen.value) {
    closeSettings();
    return;
  }
  const mod = event.ctrlKey || event.metaKey;
  if (mod && event.key.toLowerCase() === "r") {
    event.preventDefault();
    void start();
  }
  if (mod && event.shiftKey && event.key.toLowerCase() === "c") {
    event.preventDefault();
    void copySummary();
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  window.addEventListener("wheel", onWheel, { passive: false });

  await refreshSettings();

  stopThemeWatch = watchSystemTheme(() => {
    if (settings.value.theme === "system") void applyAppearance(settings.value);
  });

  if (win) {
    try {
      const saved = await getWindowState();
      if (saved) {
        await win.setSize(new PhysicalSize(saved.width, saved.height));
        await win.setPosition(new PhysicalPosition(saved.x, saved.y));
        if (saved.maximized) await win.maximize();
      }
    } catch {
      /* fall back to the centered default size */
    } finally {
      if (!shown) {
        shown = true;
        await win.show();
      }
    }
  }

  await reloadHistory();
  const latest = history.value[0];
  if (latest) {
    result.value = latest;
    gaugeScale.value = niceScale(latest.downloadMbps);
  }

  if (isTauri) {
    unlistenProgress = await onProgress((event) => applyProgress(event));
    try {
      unlistenAuto = await listen<SpeedResult>(AUTO_EVENT, (event) => {
        void onAutoTest(event.payload);
      });
    } catch {
      /* automatic results still land in the state file */
    }
  }

  scheduleUpdateChecks();
  if (settings.value.autoUpdate) void checkUpdates(false);
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("wheel", onWheel);
  window.clearTimeout(copyTimer);
  window.clearTimeout(clearTimer);
  window.clearTimeout(noticeTimer);
  window.clearTimeout(updateTimer);
  unlistenProgress?.();
  unlistenAuto?.();
  stopThemeWatch?.();
});
</script>

<template>
  <div class="flex h-full flex-col overflow-hidden rounded-[12px] border border-line bg-shell">
    <TitleBar />

    <div class="flex min-h-0 flex-1 pl-3.5 pr-1.5 pb-1.5">
      <aside class="flex w-[17.5rem] shrink-0 flex-col pb-1.5 pr-3.5">
        <div class="flex items-center justify-between">
          <span class="text-[0.6rem] font-medium uppercase tracking-[0.16em] text-faint"
            >Live throughput</span
          >
          <span class="inline-flex items-center gap-1.5 text-[0.62rem] text-muted">
            <span
              class="h-1.5 w-1.5 rounded-full"
              :class="
                error ? 'bg-danger' : testing ? 'bg-faint animate-pulse' : result ? 'bg-positive' : 'bg-line'
              "
            />
            {{ statusLabel }}
          </span>
        </div>

        <div class="mt-4 grid place-items-center">
          <GaugeArc
            :value="gaugeValue"
            :scale="gaugeScale"
            :direction="phase === 'upload' ? 'Upload' : 'Download'"
            :active="testing"
            :fraction="fraction"
            @start="start"
          />
        </div>

        <p class="mt-1 text-center text-[0.68rem] leading-4 text-faint">{{ gaugeCaption }}</p>

        <div class="mt-5 space-y-1.5 border-t border-line pt-3">
          <div class="flex items-center justify-between gap-2 text-[0.68rem]">
            <span class="text-faint">Provider</span>
            <span class="truncate text-muted">{{ result?.provider ?? "Cloudflare" }}</span>
          </div>
          <div class="flex items-center justify-between gap-2 text-[0.68rem]">
            <span class="text-faint">Server</span>
            <span class="truncate text-muted">{{ result?.server ?? "Nearest edge" }}</span>
          </div>
          <div class="flex items-center justify-between gap-2 text-[0.68rem]">
            <span class="text-faint">Status</span>
            <span class="tabnum text-muted">{{ testing ? `${progressPercent}%` : "Idle" }}</span>
          </div>
        </div>

        <div
          class="mt-auto flex items-center gap-1.5 text-[0.6rem] text-faint"
          title="Keyboard shortcut"
        >
          <svg
            viewBox="0 0 24 24"
            class="h-3 w-3"
            fill="none"
            stroke="currentColor"
            stroke-width="1.4"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <rect x="3" y="6" width="18" height="12" rx="2.4" />
            <path d="M7 10h.01M11 10h.01M15 10h.01M7 14h10" />
          </svg>
          Ctrl + R runs a new test
        </div>
      </aside>

      <main
        class="flex min-h-0 flex-1 flex-col rounded-[20px] rounded-tl-[24px] border border-line bg-panel px-5 pb-3 pt-4"
      >
        <template v-if="!settingsOpen">
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0">
              <h1 class="text-[1.5rem] font-semibold leading-tight tracking-[-0.02em] text-ink">
                Speed test
              </h1>
              <p class="mt-0.5 truncate text-[0.72rem] text-faint">{{ subtitle }}</p>
            </div>

            <div class="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                class="flex h-8 items-center gap-1.5 rounded-xl bg-accent px-3 text-[0.76rem] font-medium text-accent-ink transition-opacity duration-100 hover:opacity-90 disabled:opacity-60"
                :disabled="testing"
                @click="start"
              >
                <svg
                  viewBox="0 0 24 24"
                  class="h-3 w-3"
                  :class="{ 'animate-spin': testing }"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="2.2"
                  stroke-linecap="round"
                >
                  <path v-if="testing" d="M12 3.5a8.5 8.5 0 1 0 8.5 8.5" />
                  <path v-else d="M8 5.5v13l11-6.5z" fill="currentColor" stroke="none" />
                </svg>
                {{ testing ? "Testing" : "Run test" }}
              </button>
              <button
                type="button"
                aria-label="Settings"
                title="Settings"
                class="grid h-8 w-8 place-items-center rounded-xl border border-line text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
                @click="openSettings"
              >
                <svg
                  viewBox="0 0 24 24"
                  class="h-3.5 w-3.5"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <circle cx="12" cy="12" r="3" />
                  <path
                    d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"
                  />
                </svg>
              </button>
            </div>
          </div>

          <div
            v-if="error"
            class="mt-3 flex items-start gap-2 rounded-xl border border-danger/30 bg-danger/5 px-3 py-2"
          >
            <svg
              viewBox="0 0 24 24"
              class="mt-px h-3.5 w-3.5 shrink-0 text-danger"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <circle cx="12" cy="12" r="9" />
              <path d="M12 8v4.5" />
              <circle cx="12" cy="16" r="0.6" fill="currentColor" stroke="none" />
            </svg>
            <p class="min-w-0 flex-1 text-[0.7rem] leading-4 text-danger">{{ error }}</p>
            <button
              type="button"
              aria-label="Dismiss error"
              class="grid h-5 w-5 shrink-0 place-items-center rounded-md text-danger/70 transition-colors duration-100 hover:bg-panel hover:text-danger"
              @click="error = null"
            >
              <svg
                viewBox="0 0 24 24"
                class="h-3 w-3"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
                stroke-linecap="round"
              >
                <path d="M6 6l12 12M18 6L6 18" />
              </svg>
            </button>
          </div>

          <div
            v-if="notice"
            class="mt-3 flex items-start gap-2 rounded-xl border border-line bg-fill/60 px-3 py-2"
          >
            <span class="mt-1 h-1.5 w-1.5 shrink-0 rounded-full bg-positive" />
            <p class="min-w-0 flex-1 text-[0.7rem] leading-4 text-muted">{{ notice }}</p>
            <button
              v-if="updateStatus === 'ready'"
              type="button"
              class="h-6 shrink-0 rounded-md bg-accent px-2 text-[0.66rem] font-medium text-accent-ink"
              @click="restartNow"
            >
              Restart
            </button>
          </div>

          <div class="mt-3 grid grid-cols-4 gap-2">
            <div
              v-for="tile in tiles"
              :key="tile.key"
              class="rounded-xl border border-line px-3 py-2.5"
            >
              <div class="flex items-center justify-between">
                <span
                  class="text-[0.58rem] font-medium uppercase tracking-[0.1em] text-faint"
                  >{{ tile.label }}</span
                >
                <svg
                  viewBox="0 0 24 24"
                  class="h-3 w-3 text-faint"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.6"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <path v-if="tile.key === 'download'" d="M12 4v12m0 0 4.5-4.5M12 16l-4.5-4.5" />
                  <path v-else-if="tile.key === 'upload'" d="M12 20V8m0 0 4.5 4.5M12 8 7.5 12.5" />
                  <template v-else-if="tile.key === 'ping'">
                    <path d="M3 12h4l2.5-5 3.5 10 2.5-5h5.5" />
                  </template>
                  <template v-else>
                    <path d="M4 14c2.5-5 4.5-5 7 0s4.5 5 7 0" />
                  </template>
                </svg>
              </div>
              <div class="mt-1 flex items-baseline gap-1 tabnum">
                <span class="text-[1.35rem] font-semibold leading-none tracking-[-0.02em] text-ink">{{
                  tile.value
                }}</span>
                <span class="text-[0.6rem] text-muted">{{ tile.unit }}</span>
              </div>
            </div>
          </div>

          <div
            class="mt-2.5 flex items-center justify-between gap-3 rounded-xl border border-line px-3.5 py-2.5"
          >
            <div class="min-w-0">
              <p class="text-[0.58rem] font-medium uppercase tracking-[0.1em] text-faint">
                Public IP
              </p>
              <p class="mt-0.5 truncate font-mono text-[0.8rem] text-ink">
                {{ result?.wanIp || "—" }}
              </p>
            </div>

            <div class="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                class="flex h-7 items-center gap-1.5 rounded-lg border border-line px-2.5 text-[0.72rem] font-medium text-muted transition-colors duration-100 hover:bg-fill hover:text-ink disabled:opacity-50"
                :disabled="!result?.wanIp"
                @click="copyIp"
              >
                <svg
                  viewBox="0 0 24 24"
                  class="h-3 w-3"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <rect x="9" y="9" width="11" height="11" rx="2" />
                  <path d="M5 15V5a2 2 0 0 1 2-2h10" />
                </svg>
                Copy IP
              </button>
              <button
                type="button"
                class="flex h-7 items-center gap-1.5 rounded-lg bg-accent px-2.5 text-[0.72rem] font-medium text-accent-ink transition-opacity duration-100 hover:opacity-90 disabled:opacity-60"
                :disabled="!result"
                @click="copySummary"
              >
                <svg
                  viewBox="0 0 24 24"
                  class="h-3 w-3"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="2"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <path d="M20 6L9 17l-5-5" />
                </svg>
                {{ copiedMain ? "Copied" : "Copy result" }}
              </button>
            </div>
          </div>

          <div class="mt-3 flex min-h-0 flex-1 flex-col">
            <HistoryList
              :history="visibleHistory"
              :hidden-auto-count="hiddenAutoCount"
              :copied-id="copiedId"
              :confirming-clear="confirmingClear"
              @copy="copyEntry"
              @clear="askClear"
              @test="start"
            />
          </div>

          <div
            class="mt-2 flex shrink-0 items-center justify-between border-t border-line pt-2 text-[0.62rem] text-faint"
          >
            <span class="inline-flex items-center gap-1">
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
              Stored on this device
            </span>
            <span
              class="tabnum"
              :title="
                hiddenAutoCount
                  ? `${hiddenAutoCount} automatic test${hiddenAutoCount === 1 ? '' : 's'} hidden by settings`
                  : undefined
              "
              >{{ visibleHistory.length }}/{{ settings.historyLimit }} saved</span
            >
          </div>
        </template>

        <SettingsPanel
          v-else
          :settings="settings"
          :saving="savingSettings"
          :version="appVersion"
          :update-status="updateStatus"
          :update-version="updateVersion"
          :update-progress="updateProgress"
          @close="closeSettings"
          @update="updateSettings"
          @check-update="checkUpdates(true)"
          @install-update="installUpdateNow"
          @restart="restartNow"
        />
      </main>
    </div>
  </div>
</template>
