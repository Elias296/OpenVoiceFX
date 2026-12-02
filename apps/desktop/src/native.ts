import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useSyncExternalStore } from "react";
import presetData from "../../../presets/voices/factory.json";
import communityData from "../../../presets/voices/community.json";
import type { Boot, Catalog, Devices, Live, Preset } from "./types";

type TestBridge = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;
declare global { interface Window { __OVFX_TEST__?: TestBridge } }

export const emptyDevices: Devices = { inputs: [], outputs: [], cables: [] };

export const studioDefaults: Boot = {
  settings: {
    theme: "dark", language: "en", tray: false, autostart: false, bypass: false, onboardingDone: false,
    selectedVoice: "robot", route: {input:null, monitor:null, cable:null, bufferSize:256, sampleRate:48000},
    ai: {id:"graphite", quality:"fast", device:"auto", pitch:0},
    mix: [1,1,1,0.8,0.65,0.95].map(volume => ({volume, mute:false, solo:false})), stopHotkey: null,
  },
  voices: presetData as Preset[], sounds: [], favorites: [], recent: [], effects: [],
  models: [{id:"graphite",name:"Graphite",license:"MIT"}], runtimeAvailable: false, portable: false, warning:null,
};

export async function native<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (import.meta.env.DEV && window.__OVFX_TEST__) return window.__OVFX_TEST__<T>(command, args);
  if (isTauri()) return invoke<T>(command, args);
  if (command === "boot") return studioDefaults as T;
  if (command === "devices") return emptyDevices as T;
  if (command === "live") return emptyLive as T;
  if (command === "community_catalog" && !args?.refresh) return {catalog: communityData as Catalog, online: false} as T;
  throw new Error("Open this workspace in the Windows desktop application to use audio and file operations.");
}

export function desktopAvailable() { return isTauri(); }

export function subscribeNative(event: string, handler: (value: string) => void) {
  if (!isTauri()) return () => {};
  const subscription = listen<string>(event, e => handler(e.payload));
  return () => { void subscription.then(clean => clean()).catch(() => undefined); };
}

export const emptyLive: Live = {
  running:false, capturing:false, cableOpen:false, inputName:null, outputName:null, cableName:null,
  sampleRate:null, blockFrames:null, latencyMs:null, dspMs:null, xruns:0, levels:[0,0,0,0,0,0],
  wave:[], spectrum:[], playing:[], recording:false, recordingMs:0, feedbackGuard:false,
  error:null, provider:null, modelDrops:0, system:{cpu:null,gpu:null},
  muted:false, monitoring:false, bypass:false, aiEnabled:false,
};

let latest = emptyLive;
let pending = false;
const subscribers = new Set<() => void>();

export async function refreshLive() {
  if (pending) return;
  pending = true;
  try {
    const next = await native<Live>("live");
    if (JSON.stringify(next) === JSON.stringify(latest)) return;
    latest = next;
    for (const notify of subscribers) notify();
  } catch {
    // The main request already reports transport failures. Polling retries automatically.
  } finally { pending = false; }
}

function subscribeLive(notify: () => void) {
  subscribers.add(notify);
  return () => { subscribers.delete(notify); };
}
const liveSnapshot = () => latest;

export function useLive() { return useSyncExternalStore(subscribeLive, liveSnapshot); }
