<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "../lib/api";

const win = isTauri ? getCurrentWindow() : null;
const appVersion = __APP_VERSION__;

const minimize = () => void win?.minimize();
const toggleMaximize = () => void win?.toggleMaximize();
const close = () => void win?.close();
</script>

<template>
  <header
    data-tauri-drag-region
    class="flex h-9 shrink-0 select-none items-center justify-between pl-3 pr-1.5"
    @dblclick="toggleMaximize"
  >
    <div data-tauri-drag-region class="flex min-w-0 items-center gap-2">
      <span
        class="grid h-[1.15rem] w-[1.15rem] place-items-center rounded-[5px] bg-accent text-accent-ink"
      >
        <svg
          viewBox="0 0 24 24"
          class="h-3 w-3"
          fill="none"
          stroke="currentColor"
          stroke-width="2.1"
          stroke-linecap="round"
        >
          <path d="M4 17a8 8 0 0 1 16 0" />
          <path d="M12 17l4.2-5.4" />
        </svg>
      </span>
      <span class="truncate text-[0.78rem] font-medium tracking-[-0.01em] text-ink/80"
        >Speedster</span
      >
      <span
        class="rounded-[4px] border border-line bg-panel px-1 py-px text-[0.6rem] font-medium tracking-[0.02em] text-muted"
        >v{{ appVersion }}</span
      >
    </div>

    <div class="flex items-center">
      <button
        type="button"
        aria-label="Minimize"
        title="Minimize"
        class="grid h-8 w-9 place-items-center rounded-md text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
        @click="minimize"
      >
        <svg
          viewBox="0 0 24 24"
          class="h-3.5 w-3.5"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
        >
          <path d="M5 12h14" />
        </svg>
      </button>
      <button
        type="button"
        aria-label="Maximize"
        title="Maximize"
        class="grid h-8 w-9 place-items-center rounded-md text-muted transition-colors duration-100 hover:bg-fill hover:text-ink"
        @click="toggleMaximize"
      >
        <svg
          viewBox="0 0 24 24"
          class="h-3 w-3"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
        >
          <rect x="5.5" y="5.5" width="13" height="13" rx="1.8" />
        </svg>
      </button>
      <button
        type="button"
        aria-label="Close"
        title="Close"
        class="grid h-8 w-9 place-items-center rounded-md text-muted transition-colors duration-100 hover:bg-[#e5484d] hover:text-white"
        @click="close"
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
  </header>
</template>
