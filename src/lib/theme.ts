import { getCurrentWebview } from "@tauri-apps/api/webview";
import { isTauri, type Settings, type ThemeMode } from "./api";

export const MIN_ZOOM = 0.8;
export const MAX_ZOOM = 1.8;

export function resolveTheme(mode: ThemeMode): "light" | "dark" {
  if (mode === "system") {
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  return mode;
}

export function clampZoom(value: number): number {
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, Math.round(value * 100) / 100));
}

export async function applyZoom(zoom: number): Promise<void> {
  const value = clampZoom(zoom);
  if (isTauri) {
    try {
      await getCurrentWebview().setZoom(value);
      return;
    } catch {
      /* fall back to CSS zoom below */
    }
  }
  document.documentElement.style.zoom = String(value);
}

export async function applyAppearance(settings: Settings): Promise<void> {
  const root = document.documentElement;
  const mode = resolveTheme(settings.theme);
  const dark = mode === "dark";

  root.classList.toggle("dark", dark);
  root.style.setProperty(
    "--font-family",
    `${settings.fontFamily}, Verdana, Geneva, "Segoe UI", Tahoma, sans-serif`,
  );
  root.style.setProperty("--font-scale", String(settings.fontScale));
  root.style.setProperty("--accent", settings.accent || (dark ? "#ECEDEF" : "#0F1117"));
  root.style.setProperty("--accent-ink", dark ? "#212225" : "#FFFFFF");

  await applyZoom(settings.zoom);
}

export function watchSystemTheme(onChange: () => void): () => void {
  const query = window.matchMedia("(prefers-color-scheme: dark)");
  const handler = () => onChange();
  query.addEventListener("change", handler);
  return () => query.removeEventListener("change", handler);
}
