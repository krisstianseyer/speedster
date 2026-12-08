import { isTauri } from "./api";

export type UpdateStatus =
  | "idle"
  | "checking"
  | "current"
  | "available"
  | "downloading"
  | "ready"
  | "error";

interface PendingUpdate {
  version: string;
  downloadAndInstall: (
    onEvent?: (event: { event: string; data?: { contentLength?: number; chunkLength?: number } }) => void,
  ) => Promise<void>;
}

let pending: PendingUpdate | null = null;

export function pendingVersion(): string | null {
  return pending?.version ?? null;
}

/** Returns the newer version, or null when the app is already current. */
export async function checkForUpdate(): Promise<string | null> {
  if (!isTauri) return null;
  const { check } = await import("@tauri-apps/plugin-updater");
  const update = await check();
  if (!update) {
    pending = null;
    return null;
  }
  pending = update as unknown as PendingUpdate;
  return update.version;
}

export async function installUpdate(
  onProgress: (percent: number) => void,
): Promise<void> {
  if (!pending) throw new Error("No update is ready to install.");
  let downloaded = 0;
  await pending.downloadAndInstall((event) => {
    if (event.event === "Started") {
      downloaded = 0;
      return;
    }
    if (event.event === "Progress" && event.data) {
      downloaded += event.data.chunkLength ?? 0;
      const total = event.data.contentLength ?? 0;
      if (total > 0) onProgress(Math.min(99, Math.round((downloaded / total) * 100)));
    }
  });
  onProgress(100);
}

export async function restartApp(): Promise<void> {
  if (!isTauri) return;
  const { relaunch } = await import("@tauri-apps/plugin-process");
  await relaunch();
}
