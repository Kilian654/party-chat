import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { ChatEvent } from "./types";

export const native = isTauri();

/** Ruft einen Befehl des Rust-Kerns auf. Fehler kommen als lesbarer deutscher Text. */
export async function call<T = null>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (native) return invoke<T>("call", { cmd, args });
  const r = await fetch(`/call/${cmd}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(args),
  });
  const body = await r.json();
  if (!r.ok) throw body;
  return body;
}

export async function subscribe(cb: (e: ChatEvent) => void) {
  if (native) {
    await listen<ChatEvent>("chat", (e) => cb(e.payload));
    return;
  }
  const es = new EventSource("/events");
  es.onmessage = (e) => cb(JSON.parse(e.data));
  await new Promise((ok) => (es.onopen = ok));
}

/** Meldet, ob gerade Dateien über dem Fenster schweben, und die Pfade beim Loslassen. */
export async function onFileDrop(hover: (over: boolean) => void, drop: (paths: string[]) => void) {
  if (!native) return;
  await getCurrentWebview().onDragDropEvent(({ payload: p }) => {
    if (p.type === "enter") hover(p.paths.length > 0);
    else if (p.type === "leave") hover(false);
    else if (p.type === "drop") {
      hover(false);
      drop(p.paths);
    }
  });
}

export const pickOpen = () =>
  native ? invoke<string[]>("pick_open") : Promise.resolve([prompt("Pfad")].filter((p) => p !== null));
export const pickSave = (name: string) =>
  native ? invoke<string | null>("pick_save", { name }) : Promise.resolve(prompt("Pfad", name));
export const autostart = (set?: boolean) => (native ? invoke<boolean>("autostart", { set }) : Promise.resolve(false));
export const trayAvailable = () => (native ? invoke<boolean>("tray_available") : Promise.resolve(true));
