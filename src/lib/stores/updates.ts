import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { get, writable } from "svelte/store";
import type { AvailableUpdate, UpdateProgress } from "#lib/types.ts";

export type UpdateState =
  | { kind: "unknown" }
  | { kind: "checking" }
  | { kind: "current" }
  | { kind: "available"; version: string; installable: boolean }
  /** `percent` is null while the size is unknown, 100 while it's being installed. */
  | { kind: "installing"; version: string; percent: number | null }
  | { kind: "ready"; version: string };

export const update = writable<UpdateState>({ kind: "unknown" });
/** Why the last check, update or restart failed. */
export const updateError = writable<unknown>(null);

const AUTO_KEY = "laufzeit:look-for-updates";
const DAY = 24 * 60 * 60 * 1000;

function readAuto(): boolean {
  try {
    return localStorage.getItem(AUTO_KEY) !== "off";
  } catch {
    return true;
  }
}

/** Whether Laufzeit looks for updates by itself. */
export const autoCheck = writable(readAuto());

export function setAutoCheck(on: boolean): void {
  autoCheck.set(on);
  try {
    localStorage.setItem(AUTO_KEY, on ? "on" : "off");
  } catch {
    // Without localStorage it holds until the next start.
  }
}

/** Looks for a newer version; not while one is being installed or waits for the restart. */
export async function checkForUpdate(): Promise<void> {
  const before = get(update);
  if (before.kind === "checking" || before.kind === "installing" || before.kind === "ready") return;
  update.set({ kind: "checking" });
  updateError.set(null);
  try {
    const found = await invoke<AvailableUpdate | null>("check_for_update");
    update.set(found ? { kind: "available", ...found } : { kind: "current" });
  } catch (e) {
    update.set(before);
    throw e;
  }
}

/** Looks for updates now and once a day, unless that's switched off; offline it stays silent. */
export function watchForUpdates(): () => void {
  const look = () => {
    if (get(autoCheck)) checkForUpdate().catch(() => {});
  };
  look();
  const timer = setInterval(look, DAY);
  return () => clearInterval(timer);
}

export async function installUpdate(): Promise<void> {
  const before = get(update);
  if (before.kind !== "available") return;
  updateError.set(null);
  update.set({ kind: "installing", version: before.version, percent: null });
  const stop = await listen<UpdateProgress>("update-progress", ({ payload }) => {
    const percent = payload.total ? Math.floor((payload.downloaded / payload.total) * 100) : null;
    update.set({ kind: "installing", version: payload.version, percent });
  });
  try {
    // The newest one at that moment, which may be newer than the one that was found.
    const installed = await invoke<string>("install_update");
    update.set({ kind: "ready", version: installed });
  } catch (e) {
    update.set(before);
    throw e;
  } finally {
    stop();
  }
}

export async function restartAfterUpdate(): Promise<void> {
  updateError.set(null);
  await invoke("restart_after_update");
}

/** Opens what's new in `version` in the browser, with its packages. */
export async function openUpdatePage(version: string): Promise<void> {
  await invoke("open_update_page", { version });
}
