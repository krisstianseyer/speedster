import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface SpeedResult {
  id: string;
  downloadMbps: number;
  uploadMbps: number;
  pingMs: number;
  jitterMs: number;
  wanIp: string;
  ipVersion: 4 | 6;
  provider: string;
  server: string;
  testedAt: string;
  auto: boolean;
}

export interface WindowState {
  x: number;
  y: number;
  width: number;
  height: number;
  maximized: boolean;
}

export type ThemeMode = "light" | "dark" | "system";

export interface Settings {
  autoTest: boolean;
  intervalSeconds: number;
  showAutoTests: boolean;
  historyLimit: number;
  autoUpdate: boolean;
  updateIntervalSeconds: number;
  autoStart: boolean;
  minimizeToTray: boolean;
  theme: ThemeMode;
  accent: string;
  fontFamily: string;
  fontScale: number;
  zoom: number;
}

export const DEFAULT_SETTINGS: Settings = {
  autoTest: false,
  intervalSeconds: 1800,
  showAutoTests: true,
  historyLimit: 50,
  autoUpdate: true,
  updateIntervalSeconds: 21600,
  autoStart: false,
  minimizeToTray: false,
  theme: "system",
  accent: "",
  fontFamily: "Verdana",
  fontScale: 1,
  zoom: 1,
};

/// One test per minute is the shortest interval allowed, so the free test
/// endpoints are not hammered by automatic runs.
export const MIN_INTERVAL_SECONDS = 60;
export const MAX_INTERVAL_SECONDS = 30 * 24 * 60 * 60;
export const MIN_UPDATE_INTERVAL_SECONDS = 15 * 60;
export const MIN_HISTORY_LIMIT = 10;
export const MAX_HISTORY_LIMIT = 1000;

export const UNIT_OPTIONS = [
  { label: "seconds", seconds: 1 },
  { label: "minutes", seconds: 60 },
  { label: "hours", seconds: 3600 },
  { label: "days", seconds: 86400 },
] as const;

export function splitInterval(totalSeconds: number): { value: number; unit: number } {
  const seconds = Math.max(1, Math.round(totalSeconds));
  for (const unit of [86400, 3600, 60]) {
    if (seconds % unit === 0) return { value: seconds / unit, unit };
  }
  return { value: seconds, unit: 1 };
}

export function unitLabel(unit: number): string {
  const match = UNIT_OPTIONS.find((option) => option.seconds === unit);
  return match ? match.label : "seconds";
}

export function describeInterval(totalSeconds: number): string {
  const { value, unit } = splitInterval(totalSeconds);
  const label = unitLabel(unit);
  const single = value === 1 ? label.slice(0, -1) : label;
  return `${value} ${single}`;
}

export const KO_FI_URL = "https://ko-fi.com/krisstian";

export const FONT_OPTIONS = [
  "Verdana",
  "Inter",
  "Segoe UI",
  "Tahoma",
  "Trebuchet MS",
  "Georgia",
  "Consolas",
  "Cascadia Mono",
] as const;

export const ACCENT_OPTIONS: { label: string; value: string }[] = [
  { label: "Default", value: "" },
  { label: "Blue", value: "#2f6fed" },
  { label: "Teal", value: "#0d9488" },
  { label: "Green", value: "#15803d" },
  { label: "Violet", value: "#7c3aed" },
  { label: "Rose", value: "#e11d48" },
  { label: "Amber", value: "#b45309" },
];

export const FONT_SCALE_OPTIONS = [
  { label: "Small", value: 0.9 },
  { label: "Normal", value: 1 },
  { label: "Large", value: 1.12 },
  { label: "X-Large", value: 1.25 },
] as const;

export interface ProgressEvent {
  phase: "connect" | "ping" | "download" | "upload" | "done";
  mbps: number;
  fraction: number;
}

export const PROGRESS_EVENT = "speed://progress";
export const FINISHED_EVENT = "speed://finished";
export const AUTO_EVENT = "speed://auto-test";

export const HISTORY_LIMIT = 50;

export const isTauri = "__TAURI_INTERNALS__" in window;

export const REPO_URL = "https://github.com/krisstianseyer/speedster";
export const REPO_LABEL = "github.com/krisstianseyer/speedster";

export async function openRepo(): Promise<void> {
  if (isTauri) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(REPO_URL);
    return;
  }
  window.open(REPO_URL, "_blank", "noopener");
}

export async function openKoFi(): Promise<void> {
  if (isTauri) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(KO_FI_URL);
    return;
  }
  window.open(KO_FI_URL, "_blank", "noopener");
}

const HISTORY_KEY = "speedster:history";
const SETTINGS_KEY = "speedster:settings";

function previewHistory(): SpeedResult[] {
  try {
    const raw = localStorage.getItem(HISTORY_KEY);
    return raw ? (JSON.parse(raw) as SpeedResult[]) : [];
  } catch {
    return [];
  }
}

function savePreview(entries: SpeedResult[]): SpeedResult[] {
  const trimmed = entries.slice(0, HISTORY_LIMIT);
  localStorage.setItem(HISTORY_KEY, JSON.stringify(trimmed));
  return trimmed;
}

export async function runSpeedTest(): Promise<SpeedResult> {
  if (isTauri) return invoke<SpeedResult>("run_speed_test");
  throw new Error("Speed tests run in the desktop app.");
}

export async function loadHistory(): Promise<SpeedResult[]> {
  if (isTauri) return invoke<SpeedResult[]>("load_history");
  return previewHistory();
}

export async function clearHistory(): Promise<void> {
  if (isTauri) return invoke("clear_history");
  localStorage.removeItem(HISTORY_KEY);
}

export async function recordPreview(result: SpeedResult): Promise<SpeedResult[]> {
  return savePreview([result, ...previewHistory()]);
}

export async function loadSettings(): Promise<Settings> {
  if (isTauri) {
    const stored = await invoke<Settings>("load_settings");
    return { ...DEFAULT_SETTINGS, ...stored };
  }
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (raw) return { ...DEFAULT_SETTINGS, ...(JSON.parse(raw) as Partial<Settings>) };
  } catch {
    /* fall back to defaults */
  }
  return { ...DEFAULT_SETTINGS };
}

export async function saveSettings(settings: Settings): Promise<Settings> {
  if (isTauri) return invoke<Settings>("save_settings", { settings });
  localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  return settings;
}

export async function getWindowState(): Promise<WindowState | null> {
  if (!isTauri) return null;
  return invoke<WindowState | null>("get_window_state");
}

export async function onProgress(
  handler: (event: ProgressEvent) => void,
): Promise<UnlistenFn | null> {
  if (!isTauri) return null;
  return listen<ProgressEvent>(PROGRESS_EVENT, (event) => handler(event.payload));
}

export async function onAutoTest(handler: (result: SpeedResult) => void): Promise<UnlistenFn | null> {
  if (!isTauri) return null;
  return listen<SpeedResult>(AUTO_EVENT, (event) => handler(event.payload));
}

export function formatSpeed(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "0.0";
  if (value >= 1000) return (value / 1000).toFixed(2);
  if (value >= 100) return value.toFixed(0);
  return value.toFixed(1);
}

export function speedUnit(value: number): string {
  return value >= 1000 ? "Gbps" : "Mbps";
}

export function formatMs(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "0";
  return value >= 100 ? value.toFixed(0) : value.toFixed(1);
}

export function summaryLine(result: SpeedResult): string {
  const down = `${formatSpeed(result.downloadMbps)} ${speedUnit(result.downloadMbps)}`;
  const up = `${formatSpeed(result.uploadMbps)} ${speedUnit(result.uploadMbps)}`;
  return `${down} down · ${up} up · ${formatMs(result.pingMs)} ms ping`;
}

export function relativeTime(iso: string): string {
  const then = new Date(iso).getTime();
  if (Number.isNaN(then)) return "";
  const seconds = Math.max(0, Math.round((Date.now() - then) / 1000));
  if (seconds < 45) return "just now";
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} hr ago`;
  const days = Math.round(hours / 24);
  if (days < 7) return `${days} d ago`;
  return new Date(then).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

export function timeLabel(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
}

export function dateLabel(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

/** Browser-only simulation so the interface can be reviewed without Tauri. */
export async function runPreviewTest(
  onTick: (event: ProgressEvent) => void,
): Promise<SpeedResult> {
  const peakDown = 180 + Math.random() * 620;
  const peakUp = 18 + Math.random() * 60;
  const ping = 6 + Math.random() * 14;
  const jitter = 0.4 + Math.random() * 2.2;
  const started = Date.now();
  const total = 6000;

  await new Promise<void>((resolve) => {
    const timer = window.setInterval(() => {
      const elapsed = Date.now() - started;
      const progress = Math.min(1, elapsed / total);
      let phase: ProgressEvent["phase"] = "ping";
      let mbps = 0;
      if (progress > 0.12) {
        phase = progress > 0.55 ? "upload" : "download";
        const local = phase === "download" ? (progress - 0.12) / 0.43 : (progress - 0.55) / 0.45;
        const peak = phase === "download" ? peakDown : peakUp;
        mbps = peak * Math.min(1, local * 1.35) * (0.92 + Math.random() * 0.16);
      }
      onTick({ phase, mbps, fraction: progress });
      if (progress >= 1) {
        window.clearInterval(timer);
        resolve();
      }
    }, 120);
  });

  return {
    id: `preview-${started}`,
    downloadMbps: peakDown * 0.94,
    uploadMbps: peakUp * 0.93,
    pingMs: ping,
    jitterMs: jitter,
    wanIp: "203.0.113.42",
    ipVersion: 4,
    provider: "Cloudflare",
    server: "Miami (MIA)",
    testedAt: new Date().toISOString(),
    auto: false,
  };
}
