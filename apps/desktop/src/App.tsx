import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import {
  AudioLines, ChevronRight, CircleAlert, FlaskConical, Globe2, Headphones, House,
  Layers2, Maximize, Mic, MicOff, Minus, PanelTop, Search, Settings2, SlidersHorizontal,
  Sparkles, Square, Star, Volume2, X,
} from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { desktopAvailable, useLive } from "./native";
import { useStudio } from "./studio";
import { Button, Level, Toggle, voiceName } from "./ui";
import { VoiceLibrary, Featured } from "./pages/Voices";
import { VoiceLab } from "./pages/Lab";
import { Soundboard } from "./pages/Soundboard";
import { AiPage } from "./pages/Ai";
import { Community } from "./pages/Community";
import { Mixer, SignalPanel } from "./pages/Signal";
import { SettingsPage, Setup } from "./pages/Settings";

const PAGES = [
  ["home","Home","Übersicht",House],
  ["voices","Voice Changer","Stimmen",AudioLines],
  ["ai","AI Voices","KI-Stimmen",Sparkles],
  ["lab","Voice Lab","Voice Lab",FlaskConical],
  ["soundboard","Soundboard","Soundboard",Layers2],
  ["mixer","Audio Mixer","Audio-Mixer",SlidersHorizontal],
  ["community","Community","Community",Globe2],
  ["favorites","Favorites","Favoriten",Star],
  ["settings","Settings","Einstellungen",Settings2],
] as const;
type Page = typeof PAGES[number][0] | "overlay";

function pageSnapshot(): Page {
  const page = location.hash.slice(1).split("?")[0];
  return page === "overlay" || PAGES.some(([key]) => key === page) ? page as Page : "home";
}
function pageChanges(notify: () => void) {
  window.addEventListener("hashchange", notify);
  return () => window.removeEventListener("hashchange", notify);
}

function WindowControls({ mini = false }: { mini?: boolean }) {
  const { t, report } = useStudio();
  function action(kind: "minimize" | "toggleMaximize" | "close") {
    if (!desktopAvailable()) { if (mini) location.hash = "home"; return; }
    void getCurrentWindow()[kind]().catch(error => report(String(error),true));
  }
  return <div className="window-actions">
    {!mini && <><Button icon={Minus} label={t("Minimize","Minimieren")} onClick={() => action("minimize")}/><Button icon={Maximize} label={t("Maximize or restore","Maximieren oder wiederherstellen")} onClick={() => action("toggleMaximize")}/></>}
    <Button className="window-close" icon={X} label={t("Close window","Fenster schließen")} onClick={() => action("close")}/>
  </div>;
}

function Notice() {
  const { message, dismiss, data, t } = useStudio();
  const live = useLive();
  const text = message?.text ?? live.error ?? data.warning;
  if (!text) return null;
  const error = message?.error || !!live.error;
  return <div className={`toast ${error ? "error" : ""}`}>
    {error && <CircleAlert aria-hidden="true" size={18}/>}
    <span role={error ? "alert" : "status"}>{text}</span>
    {message && <Button icon={X} label={t("Dismiss message","Meldung schließen")} onClick={dismiss} tone="quiet"/>}
  </div>;
}

function Transport() {
  const { data, devices, t, run, sync } = useStudio();
  const live = useLive();
  const route = data.settings.route;
  const monitor = live.outputName ?? devices.outputs.find(x => x.id === route.monitor)?.name
    ?? devices.outputs.find(x => x.isDefault && !x.isVirtual)?.name ?? t("System default","Systemstandard");
  return <footer className="transport" aria-label={t("Audio controls","Audiosteuerung")}>
    <div className="transport-input">
      <Button className={`mic-main ${live.capturing ? "mic-on" : ""}`} tone="primary" icon={live.capturing ? Mic : MicOff}
        label={live.capturing ? t("Stop microphone","Mikrofon stoppen") : t("Start microphone","Mikrofon starten")}
        onClick={() => void run(live.capturing ? "stop_audio" : "start_audio")}/>
      <div className="transport-state"><strong>{t("Microphone","Mikrofon")}</strong><span className={live.capturing && !live.muted ? "online" : ""}>{live.capturing ? live.muted ? t("Muted","Stumm") : t("Live","Live") : t("Off","Aus")}</span></div>
      <Level value={live.levels[0]} label={t("Microphone level","Mikrofonpegel")} segments={12}/>
      <Button icon={MicOff} tone="quiet" label={t("Mute microphone","Mikrofon stummschalten")} aria-pressed={live.muted}
        onClick={() => void run("audio_control",{kind:"mute",value:!live.muted})}/>
    </div>
    <div className="transport-voice">
      <Toggle label={t("Voice effect","Stimmeffekt")} checked={!(live.running ? live.bypass : data.settings.bypass)}
        onChange={() => void run("audio_control",{kind:"bypass",value:!(live.running ? live.bypass : data.settings.bypass)}).then(() => sync("boot"))}/>
      <select aria-label={t("Active voice","Aktive Stimme")} value={data.settings.selectedVoice} onChange={event => void sync("select_voice",{id:event.currentTarget.value})}>
        {data.voices.map(preset => <option key={preset.id} value={preset.id}>{voiceName(preset,t)}</option>)}
      </select>
    </div>
    <div className="transport-output">
      <Toggle label={t("Monitoring","Monitoring")} checked={live.monitoring} disabled={!live.capturing}
        onChange={() => void run("audio_control",{kind:"monitor",value:!live.monitoring})}/>
      <Button icon={Square} label={t("Stop all sounds","Alle Sounds stoppen")} disabled={!live.playing.length} onClick={() => void run("stop_sounds")} />
      <a className="output-link" href="#settings" title={monitor}><Headphones aria-hidden="true" size={17}/><span>{monitor}</span></a>
    </div>
  </footer>;
}

function MiniOverlay() {
  const { data, t, run } = useStudio();
  const live = useLive();
  const preset = data.voices.find(v => v.id === data.settings.selectedVoice);
  return <div className="mini">
    <header data-tauri-drag-region><img src="/mark.svg" alt="" width="24" height="24"/><strong translate="no">OpenVoiceFX</strong><span>{t("Mini control","Mini-Steuerung")}</span><WindowControls mini/></header>
    <div className="mini-info"><div><strong>{live.aiEnabled && !live.bypass ? t("AI Voice","KI-Stimme") : preset ? voiceName(preset,t) : "—"}</strong><span className={live.capturing ? "online" : ""}>{live.capturing ? t("Microphone live","Mikrofon aktiv") : t("Microphone off","Mikrofon aus")}</span></div>
      <Level value={live.levels[0]} label={t("Microphone level","Mikrofonpegel")} segments={15}/></div>
    <div className="mini-buttons">
      <Button icon={MicOff} aria-pressed={live.muted} onClick={() => void run("audio_control",{kind:"mute",value:!live.muted})}>{live.muted?t("Unmute","Ton ein"):t("Mute mic","Stumm")}</Button>
      <Button icon={AudioLines} aria-pressed={live.bypass} onClick={() => void run("audio_control",{kind:"bypass",value:!live.bypass})}>{t("Bypass effect","Effekt umgehen")}</Button>
      <Button icon={Square} disabled={!live.playing.length} onClick={() => void run("stop_sounds")}>{t("Stop sounds","Sounds stoppen")}</Button>
    </div>
    <Notice/>
  </div>;
}

export function App() {
  const page = useSyncExternalStore(pageChanges, pageSnapshot);
  const { data, t, run } = useStudio();
  const [query, setQuery] = useState("");
  const [setup, setSetup] = useState(false);
  const search = useRef<HTMLInputElement>(null);
  const stage = useRef<HTMLElement>(null);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") { event.preventDefault(); search.current?.focus(); }
    };
    window.addEventListener("keydown",handler);
    return () => window.removeEventListener("keydown",handler);
  },[]);
  useEffect(() => { if (stage.current) stage.current.scrollTop = 0; },[page]);

  if (page === "overlay") return <MiniOverlay/>;
  const pageData = PAGES.find(([key]) => key === page) ?? PAGES[0];
  const title = page === "home" ? t("Studio overview","Studioübersicht") : t(pageData[1],pageData[2]);
  const active = data.voices.find(p => p.id === data.settings.selectedVoice) ?? data.voices[0];
  const searchable = ["home","voices","favorites","soundboard","community","ai"].includes(page);
  return <div className="shell">
    <a className="skip" href="#main" onClick={event => {event.preventDefault(); stage.current?.focus();}}>{t("Skip to workspace","Zum Arbeitsbereich")}</a>
    <a className="brand" href="#home" aria-label={t("OpenVoiceFX home","OpenVoiceFX-Startseite")}>
      <img src="/mark.svg" width="36" height="36" alt=""/><span translate="no">OpenVoice<span>FX</span></span>
    </a>
    <header className="titlebar" data-tauri-drag-region onDoubleClick={event => {
      if (event.target === event.currentTarget && desktopAvailable()) void getCurrentWindow().toggleMaximize();
    }}>
      <div className="breadcrumbs" data-tauri-drag-region><span>{t("Studio","Studio")}</span><ChevronRight aria-hidden="true" size={13}/><strong>{title}</strong></div>
      <form className="global-search" role="search" onSubmit={event => {event.preventDefault(); if (!searchable) location.hash="voices";}}>
        <Search aria-hidden="true" size={17}/><input ref={search} aria-label={t("Search studio","Studio durchsuchen")} name="query" type="search" autoComplete="off" value={query} onChange={event => setQuery(event.target.value)} placeholder={t("Search voices, sounds, presets…","Stimmen, Sounds, Presets suchen…")}/><kbd>Ctrl K</kbd>
      </form>
      <div className="titlebar-actions"><Button icon={PanelTop} tone="quiet" label={t("Open mini overlay","Mini-Overlay öffnen")} onClick={() => void run("show_overlay")}/><WindowControls/></div>
    </header>

    <nav className="sidebar" aria-label={t("Main navigation","Hauptnavigation")}>
      {PAGES.map(([key,en,de,Icon], index) => <a key={key} href={`#${key}`} aria-current={page === key ? "page" : undefined} title={t(en,de)}
        className={`nav-link ${index === 6 || index === 8 ? "nav-space" : ""}`} onClick={() => setQuery("")}>
        <Icon size={18} aria-hidden="true"/><span>{t(en,de)}</span>
      </a>)}
      <div className="rail-foot"><span className="local-dot"/><span>{t("Local processing","Lokale Verarbeitung")}</span></div>
    </nav>

    <div className="workspace">
      <main id="main" className="stage" tabIndex={-1} ref={stage}>
        {page === "home" && <>
          <div className="page-heading"><h1>{title}</h1><Button icon={Settings2} onClick={() => setSetup(true)}>{t("Audio setup","Audio einrichten")}</Button></div>
          <Featured preset={active}/>
          <VoiceLibrary query={query} placement="home"/>
        </>}
        {page === "voices" && <VoiceLibrary query={query} placement="voices"/>}
        {page === "favorites" && <VoiceLibrary query={query} placement="favorites"/>}
        {page === "lab" && <VoiceLab/>}
        {page === "soundboard" && <Soundboard query={query}/>}
        {page === "ai" && <AiPage query={query}/>}
        {page === "mixer" && <Mixer/>}
        {page === "community" && <Community query={query}/>}
        {page === "settings" && <SettingsPage openSetup={() => setSetup(true)}/>}
      </main>
      <SignalPanel active={active} openSetup={() => setSetup(true)}/>
    </div>
    <Transport/>
    {setup && <Setup close={() => setSetup(false)}/>}
    <Notice/>
  </div>;
}
