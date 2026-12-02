export type Language = "en" | "de";
export type Translate = (english: string, german: string) => string;

export type EffectKind =
  | "pitch" | "formant" | "equalizer" | "reverb" | "echo" | "delay"
  | "distortion" | "chorus" | "compressor" | "noiseGate" | "flanger"
  | "vocoder" | "bitcrusher" | "ringModulator" | "autotune" | "noiseSuppression";

export interface Parameter { name: string; de: string; unit: string; min: number; max: number; step: number; default: number }
export interface EffectInfo { kind: EffectKind; name: string; de: string; parameters: Parameter[] }
export interface Effect { kind: EffectKind; enabled: boolean; values: [number, number, number, number] }
export interface Preset {
  schema: number; id: string; name: string; nameDe: string; category: string;
  description: string; descriptionDe: string; license: string; version: string; effects: Effect[];
}
export interface Sound {
  id: string; name: string; category: string; license: string; durationMs: number; volume: number;
  startMs: number; endMs: number; fadeInMs: number; fadeOutMs: number; looped: boolean;
  favorite: boolean; local: boolean; cable: boolean; hotkey: string | null;
}
export interface Model { id: string; name: string; license: string }
export interface Board { id: string; name: string; license: string; version: string }
export interface Catalog { schema: number; name: string; voices: Preset[]; boards: Board[] }
export interface CatalogResponse { catalog: Catalog; online: boolean }

export interface Endpoint { id: string; name: string; isDefault: boolean; isVirtual: boolean }
export interface Cable { name: string; playback: string; capture: string }
export interface Devices { inputs: Endpoint[]; outputs: Endpoint[]; cables: Cable[] }
export interface Route { input: string | null; monitor: string | null; cable: string | null; sampleRate: number; bufferSize: number }
export interface Channel { volume: number; mute: boolean; solo: boolean }
export interface AiSettings { id: string; pitch: number; quality: "fast" | "balanced" | "smooth"; device: "auto" | "cpu" }
export interface Settings {
  route: Route; mix: Channel[]; language: Language; theme: "dark" | "light"; tray: boolean;
  autostart: boolean; bypass: boolean; onboardingDone: boolean; selectedVoice: string; ai: AiSettings; stopHotkey: string | null;
}
export interface Boot {
  settings: Settings; voices: Preset[]; sounds: Sound[]; models: Model[]; effects: EffectInfo[];
  favorites: string[]; recent: string[]; runtimeAvailable: boolean; portable: boolean; warning: string | null;
}
export interface Live {
  running: boolean; capturing: boolean; cableOpen: boolean; inputName: string | null; outputName: string | null;
  cableName: string | null; sampleRate: number | null; blockFrames: number | null; latencyMs: number | null;
  dspMs: number | null; xruns: number; levels: number[]; wave: number[]; spectrum: number[];
  playing: string[]; recording: boolean; recordingMs: number; feedbackGuard: boolean;
  error: string | null; provider: "cpu" | "cuda" | null; modelDrops: number;
  system: { cpu: number | null; gpu: number | null }; muted: boolean; monitoring: boolean; bypass: boolean; aiEnabled: boolean;
}
