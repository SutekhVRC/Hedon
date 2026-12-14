import { INVOKE } from "@/data/constants";
import { invoke } from "@tauri-apps/api/core";
import type { AppExtensions } from "./types";

/**
 * The extensions this build was made with (none in the Hedon app), once
 * loadExtensions has run; empty until then.
 */
export let appExtensions: AppExtensions = {};

/**
 * Loads the build's extensions: its full module, or its fallback when the
 * native side asks for that (Extensions::fallback_frontend). Runs once,
 * before anything that reads appExtensions is imported (main.tsx), so only
 * the chosen module is ever loaded.
 */
export async function loadExtensions(): Promise<void> {
  let active = true;
  try {
    active = await invoke<boolean>(INVOKE.EXTENSIONS_ACTIVE);
  } catch (e) {
    // Only without the native side, e.g. a browser preview
    console.warn("Couldn't ask whether extensions are active:", e);
  }
  appExtensions = active
    ? (await import("@extensions")).default
    : (await import("@extensions-fallback")).default;
}

export type * from "./types";
