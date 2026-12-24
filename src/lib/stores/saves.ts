import { invoke } from "@tauri-apps/api/core";
import type { SaveBackup, SaveBackups } from "#lib/types.ts";

// Backups of a game's saves (see `commands::saves`).

export async function listSaveBackups(id: string): Promise<SaveBackups> {
  return await invoke<SaveBackups>("list_save_backups", { id });
}

export async function backUpSaves(id: string): Promise<SaveBackup> {
  return await invoke<SaveBackup>("back_up_saves", { id });
}

/** Puts a backup's saves in place, those from now backed up first; returns how many files. */
export async function restoreSaves(id: string, path: string): Promise<number> {
  return await invoke<number>("restore_saves", { id, path });
}

export async function deleteSaveBackup(id: string, path: string): Promise<void> {
  await invoke("delete_save_backup", { id, path });
}
