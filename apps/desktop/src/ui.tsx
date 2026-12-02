import { useEffect, useId, useRef } from "react";
import type { ButtonHTMLAttributes, CSSProperties, ReactNode, SelectHTMLAttributes } from "react";
import { AudioLines, X } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { Preset, Translate } from "./types";
import { useStudio } from "./studio";

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { icon?: LucideIcon; tone?: "primary" | "quiet" | "danger"; label?: string };
export function Button({ icon: Icon, children, tone, label, className = "", type = "button", ...props }: ButtonProps) {
  return <button type={type} className={`button ${tone ?? ""} ${!children ? "icon-button" : ""} ${className}`}
    aria-label={label} title={label} {...props}>{Icon && <Icon aria-hidden="true" size={16}/>}{children}</button>;
}

export function Toggle({ label, checked, onChange, disabled }: {label: string; checked: boolean; onChange: () => void; disabled?: boolean}) {
  return <button type="button" className="toggle" role="switch" aria-label={label} aria-checked={checked} onClick={onChange} disabled={disabled}>
    <span className="toggle-track"><span /></span><span>{label}</span>
  </button>;
}

export function Heading({ title, note, children }: { title:string; note?:string; children?:ReactNode }) {
  return <header className="page-heading"><div><h1>{title}</h1>{note && <p>{note}</p>}</div>{children && <div className="actions">{children}</div>}</header>;
}

export function Section({ title, children, actions, className = "" }: { title:string; children:ReactNode; actions?:ReactNode; className?:string }) {
  const id = useId();
  return <section aria-labelledby={id} className={`panel ${className}`}><header className="panel-heading"><h2 id={id}>{title}</h2>{actions && <div className="actions">{actions}</div>}</header>{children}</section>;
}

export function Select({ label, children, ...props }: SelectHTMLAttributes<HTMLSelectElement> & {label: string}) {
  return <label className="field"><span>{label}</span><select {...props}>{children}</select></label>;
}

export function Range({ label, value, min, max, step = 1, unit = "", onChange, onCommit, vertical = false }:
  {label:string; value:number; min:number; max:number; step?:number; unit?:string; onChange:(value:number)=>void; onCommit?:(value:number)=>void; vertical?:boolean}) {
  return <label className={`range ${vertical ? "vertical" : ""}`}>
    <span>{label}</span><input type="range" aria-label={label} min={min} max={max} step={step} value={value}
      onChange={event => onChange(event.currentTarget.valueAsNumber)}
      onPointerUp={event => onCommit?.(event.currentTarget.valueAsNumber)}
      onKeyUp={event => {
        if (["ArrowLeft","ArrowRight","ArrowUp","ArrowDown","PageUp","PageDown","Home","End"].includes(event.key)) onCommit?.(event.currentTarget.valueAsNumber);
      }}/>
    <output>{Number.isFinite(value) ? Number(value.toFixed(2)) : "—"} {unit}</output>
  </label>;
}

export function Dialog({ title, children, close, closeLabel }: {title:string; children:ReactNode; close:()=>void; closeLabel:string}) {
  const { message } = useStudio();
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);
  return <dialog ref={ref} aria-labelledby={id} onCancel={close}>
    <div className="dialog-head"><h2 id={id}>{title}</h2><Button icon={X} label={closeLabel} tone="quiet" onClick={close}/></div>
    {children}
    {message?.error && <p className="dialog-error" role="alert">{message.text}</p>}
  </dialog>;
}

export function voiceName(preset: Preset, t: Translate) { return t(preset.name,preset.nameDe); }
export function voiceDescription(preset: Preset, t: Translate) { return t(preset.description,preset.descriptionDe); }
export function categoryName(category: string,t:Translate) {
  return ({characters:t("Characters","Figuren"),timbre:t("Pitch & tone","Tonhöhe & Klang"),devices:t("Devices","Geräte"),
    spaces:t("Spaces","Räume"),custom:t("Custom","Eigene")} as Record<string,string>)[category] ?? category;
}
const factoryArt = new Set(["robot","alien","demon","angel","ghost","monster","deep","high","chipmunk","anime","cartoon","radio","walkie-talkie","megaphone","cave","underwater","glitch","cyborg","space","autotune","telephone","eight-bit","whisper","distorted","bass-boost"]);

export function Artwork({ preset, hero = false, lazy = true }: {preset:Preset;hero?:boolean;lazy?:boolean}) {
  const enhanced = hero && preset.id === "robot";
  if (!factoryArt.has(preset.id)) return <div className="generic-art"><AudioLines aria-hidden="true" size={hero ? 90 : 58}/></div>;
  return <img src={`/voices/${enhanced ? "robot-hero" : preset.id}.webp`} alt="" width={enhanced ? 1450 : 300} height={enhanced ? 900 : 300}
    loading={hero || !lazy ? "eager" : "lazy"} fetchPriority={hero ? "high" : "auto"} draggable={false}/>;
}

export function decibels(gain: number) { return gain > 0.0009 ? 20 * Math.log10(gain) : -60; }
export function meterFraction(gain: number) { return Math.min(1, Math.max(0,(decibels(gain)+60)/60)); }

export function Level({ value, label, vertical = false, segments = 28, blue = false }:
  {value:number; label:string; vertical?:boolean; segments?:number; blue?:boolean}) {
  const active = Math.floor(meterFraction(value) * segments);
  return <div className={`level ${vertical ? "level-vertical" : ""} ${blue ? "level-blue" : ""}`} role="meter"
    aria-label={label} aria-valuemin={-60} aria-valuemax={0} aria-valuenow={Math.max(-60,Math.min(0,Math.round(decibels(value))))}>
    {Array.from({length:segments},(_,i) => <span key={i} className={i < active ? "lit" : ""}/>)}
  </div>;
}

export function Wave({ values, label, envelope = false }: {values: number[];label:string;envelope?:boolean}) {
  const points = values.length ? values : Array.from({length:24}, () => 0);
  const pos = (i: number) => i * 300 / Math.max(1,points.length - 1);
  return <svg className="waveform" viewBox="0 0 300 88" preserveAspectRatio="none" role="img" aria-label={label}>
    <path d="M0 22H300M0 44H300M0 66H300" className="wave-grid"/>
    <path d={envelope
      ? points.map((point,i) => `M${pos(i).toFixed(1)} ${(44-(Math.abs(point)*38)).toFixed(1)}v${(Math.abs(point)*76).toFixed(1)}`).join("")
      : points.map((point,i) => `${i===0?"M":"L"}${pos(i).toFixed(1)} ${(44 - Math.max(-1,Math.min(1,point))*40).toFixed(1)}`).join("")}
      className="wave-signal" vectorEffect="non-scaling-stroke" />
  </svg>;
}

export function Spectrum({ values, label }: { values:number[]; label:string }) {
  const shown = values.length ? values : new Array<number>(34).fill(0);
  return <div className="spectrum" role="img" aria-label={label}>
    {shown.map((value,index) => <i key={index} style={{"--bin":value} as CSSProperties}/>)}
  </div>;
}

export function formatTime(ms: number, locale: string) {
  if (ms < 60_000) return `${new Intl.NumberFormat(locale,{minimumFractionDigits:2,maximumFractionDigits:2}).format(ms/1000)} s`;
  return `${Math.floor(ms/60000)}:${Math.floor(ms/1000%60).toString().padStart(2,"0")}`;
}
