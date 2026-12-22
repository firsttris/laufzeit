import { invoke } from "@tauri-apps/api/core";
import { writable } from "svelte/store";
import type { DirectXLayerStatus } from "#lib/types.ts";

export const directXLayers = writable<DirectXLayerStatus[]>([]);

export async function refreshDirectXLayers(): Promise<void> {
  directXLayers.set(await invoke<DirectXLayerStatus[]>("get_directx_layers_status"));
}

// Replaces each cached layer that isn't the latest release anymore.
export async function updateDirectXLayers(): Promise<void> {
  directXLayers.set(await invoke<DirectXLayerStatus[]>("update_directx_layers"));
}

// The versions of a layer to pick from, newest first.
export function listDirectXLayerVersions(layer: string): Promise<string[]> {
  return invoke<string[]>("list_directx_layer_versions", { layer });
}

// Settles a layer on a version (null: the latest again) and installs it.
export async function setDirectXLayerVersion(layer: string, version: string | null): Promise<void> {
  directXLayers.set(await invoke<DirectXLayerStatus[]>("set_directx_layer_version", { layer, version }));
}
