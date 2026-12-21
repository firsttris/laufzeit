import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { writable } from "svelte/store";
import type { AppUpdate, AppUpdateProgress } from "#lib/types.ts";

// A newer Laufzeit than the running one, or null while there's none (or
// it isn't known yet). Checked at the start and then every few hours.
export const appUpdate = writable<AppUpdate | null>(null);

// Where installing the update is: idle, downloading (with progress),
// installed (waiting for the restart) or failed.
export type AppUpdateState =
  | { step: "idle" }
  | { step: "downloading"; progress: AppUpdateProgress | null }
  | { step: "installed" }
  | { step: "failed"; error: unknown };

export const appUpdateState = writable<AppUpdateState>({ step: "idle" });

const CHECK_INTERVAL_MS = 6 * 60 * 60 * 1000;

export async function checkAppUpdate(): Promise<void> {
  try {
    appUpdate.set(await invoke<AppUpdate | null>("check_app_update"));
  } catch {
    // Offline or GitHub unreachable: only a hint, the next check tries again.
  }
}

// Checks now and every few hours; returns the function that stops it.
export function watchAppUpdates(): () => void {
  checkAppUpdate();
  const timer = setInterval(checkAppUpdate, CHECK_INTERVAL_MS);
  return () => clearInterval(timer);
}

// Downloads and installs the update; it runs after `restartApp`.
export async function installAppUpdate(): Promise<void> {
  appUpdateState.set({ step: "downloading", progress: null });
  const unlisten = await listen<AppUpdateProgress>("app-update-progress", (event) => {
    appUpdateState.set({ step: "downloading", progress: event.payload });
  });
  try {
    await invoke("install_app_update");
    appUpdateState.set({ step: "installed" });
  } catch (error) {
    appUpdateState.set({ step: "failed", error });
  } finally {
    unlisten();
  }
}

// Ends Laufzeit and starts the installed version; refused while a game runs.
export async function restartApp(): Promise<void> {
  await invoke("restart_app");
}

// The release page of `version`, for a build that can't install it itself.
export async function openUpdateRelease(version: string): Promise<void> {
  await invoke("open_release_page", { version });
}
