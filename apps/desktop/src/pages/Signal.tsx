import { useEffect, useState } from "react";
import { Activity, AudioLines, Cpu, Headphones, Layers, Mic, Monitor, Radio, Settings2, Waves } from "lucide-react";
import { useStudio } from "../studio";
import { useLive } from "../native";
import { Button, Heading, Level, Range, Section, Spectrum, Wave, decibels, voiceName } from "../ui";
import type { CSSProperties } from "react";
import type { Preset } from "../types";

export function SignalPanel({ active, openSetup }: {active:Preset; openSetup:()=>void}) {
  const { data, devices, t } = useStudio();
  const live = useLive();
  const route = data.settings.route;
  const activeModel = data.models.find(model => model.id === data.settings.ai.id)?.name;
  const mic = live.inputName ?? devices.inputs.find(item => item.id === route.input)?.name ?? t("System default","Systemstandard");
  const monitor = live.outputName ?? devices.outputs.find(item => item.id === route.monitor)?.name ?? t("System default","Systemstandard");
  const cable = live.cableName ?? devices.outputs.find(item => item.id === route.cable)?.name ?? t("Unconfigured","Nicht eingerichtet");
  const number = new Intl.NumberFormat(data.settings.language,{maximumFractionDigits:1});
  return <aside className="signal" aria-label={t("Signal monitoring","Signalüberwachung")}>
    <div className="signal-head"><h2 className="eyebrow">{t("Signal monitoring","Signalüberwachung")}</h2><span className={`status ${live.capturing ? "online" : ""}`}><i/>{live.capturing ? t("Live","Live") : t("Idle","Inaktiv")}</span></div>
    <section className="signal-block">
      <div className="signal-label"><h3>{t("Waveform","Wellenform")}</h3><span>{t("Input","Eingang")}</span></div>
      <div className="signal-plot"><Wave values={live.wave} label={t("Live microphone waveform","Live-Wellenform des Mikrofons")}/></div>
      <div className="signal-label"><h3>{t("Microphone level","Mikrofonpegel")}</h3><span className="numeric">{number.format(decibels(live.levels[0]))} dBFS</span></div>
      <Level value={live.levels[0]} label={t("Input peak","Eingangspegel")}/>
      <div className="axis"><span>−60</span><span>−48</span><span>−36</span><span>−24</span><span>−12</span><span>0</span></div>
    </section>
    <section className="signal-block">
      <div className="signal-label"><h3>{t("Frequency spectrum","Frequenzspektrum")}</h3><span>FFT</span></div>
      <Spectrum values={live.spectrum} label={t("Microphone frequency spectrum","Frequenzspektrum des Mikrofons")}/>
    </section>
    <section className="signal-block">
      <div className="signal-label"><h3>{t("System","System")}</h3></div>
      <div className="system-lines">
        {[[Cpu,"CPU",live.system.cpu],[Monitor,"GPU",live.system.gpu]].map(([Icon,name,raw]) => {
          const Glyph = Icon as typeof Cpu;
          const value = typeof raw === "number" ? raw : null;
          return <div key={String(name)}><Glyph size={15} aria-hidden="true"/><span>{String(name)}</span>
            <span className="load-bar"><i style={{"--load":`${value ?? 0}%`} as CSSProperties}/></span><strong className="numeric">{value === null ? "—" : `${number.format(value)}%`}</strong></div>;
        })}
        <div><Layers size={15} aria-hidden="true"/><span>{t("Buffer","Puffer")}</span><strong className="numeric">{live.blockFrames ?? (route.bufferSize || t("Auto","Auto"))} {t("frames","Frames")}</strong></div>
        <div title={t("Driver callback and queue estimate","Schätzung anhand der Treiber-Callbacks und Warteschlangen")}><Activity size={15} aria-hidden="true"/><span>{t("Latency est.","Latenz geschätzt")}</span><strong className="numeric">{live.latencyMs === null ? "—" : `${number.format(live.latencyMs)} ms`}</strong></div>
      </div>
    </section>
    <section className="signal-block signal-routes">
      <div className="signal-label"><h3>{t("Audio routes","Audio-Routing")}</h3><Button icon={Settings2} tone="quiet" label={t("Set up audio routes","Audio-Routing einrichten")} onClick={openSetup}/></div>
      <dl>
        <div><dt><Mic aria-hidden="true" size={15}/>{t("Input","Eingang")}</dt><dd title={mic}>{mic}</dd></div>
        <div><dt><AudioLines aria-hidden="true" size={15}/>{t("Voice FX","Stimmeffekt")}</dt><dd>{(live.running ? live.bypass : data.settings.bypass) ? t("Bypass","Bypass") : live.aiEnabled ? activeModel : voiceName(active,t)}</dd></div>
        <div><dt><Headphones aria-hidden="true" size={15}/>{t("Monitor","Monitor")}</dt><dd title={monitor}>{monitor}</dd></div>
        <div><dt><Radio aria-hidden="true" size={15}/>{t("Virtual mic","Virtuelles Mikrofon")}</dt><dd title={cable}>{cable}</dd></div>
      </dl>
      {live.feedbackGuard && <p className="feedback-text">{t("Monitoring is paused after a high input level. Toggle Monitoring to resume with headphones.","Monitoring wurde wegen hoher Pegel pausiert. Nutze Kopfhörer und schalte Monitoring erneut ein.")}</p>}
    </section>
  </aside>;
}

const channelNames = [
  ["Microphone","Mikrofon",Mic],["Voice Changer","Stimmenverzerrer",AudioLines],["AI Voice","KI-Stimme",Activity],
  ["Soundboard","Soundboard",Waves],["Monitoring","Monitoring",Headphones],["Virtual Mic","Virtuelles Mikrofon",Radio],
] as const;

export function Mixer() {
  const { t, data, settings } = useStudio();
  const live = useLive();
  const [mix,setMix] = useState(data.settings.mix);
  useEffect(() => { setMix(data.settings.mix); },[data.settings.mix]);
  function patch(index: number, patch: Partial<typeof mix[number]>,commit: boolean) {
    const next = mix.map((channel,i) => i === index ? {...channel,...patch} : channel);
    setMix(next);
    if (commit) void settings({...data.settings,mix:next});
  }
  return <>
    <Heading title={t("Audio Mixer","Audio-Mixer")} note={t("Set levels for individual sources and output buses.","Pegel für einzelne Quellen und Ausgänge einstellen.")}/>
    <div className="mixer-grid">
      {channelNames.map(([en,de,Icon],index) => {
        const channel = mix[index];
        const name = t(en,de);
        return <section className="mixer-channel panel" key={en} aria-label={name}>
          <header><Icon size={16} aria-hidden="true"/><h2>{name}</h2></header>
          <div className="channel-visual">
            <div className="vertical-axis"><span>0</span><span>−12</span><span>−24</span><span>−36</span><span>−48</span><span>−60</span></div>
            <Level value={live.levels[index]} label={name} vertical blue={index%2===0} segments={30}/>
            <Range label={t("Gain","Pegel")} vertical min={0} max={150} value={Math.round(channel.volume*100)} unit="%" onChange={value => patch(index,{volume:value/100},false)} onCommit={value => patch(index,{volume:value/100},true)}/>
          </div>
          <div className="channel-buttons">
            <Button aria-pressed={channel.mute} label={t(`Mute ${name}`,`${name} stumm`)} onClick={() => patch(index,{mute:!channel.mute},true)}>M</Button>
            <Button aria-pressed={channel.solo} label={t(`Solo ${name}`,`${name} solo`)} onClick={() => patch(index,{solo:!channel.solo},true)}>S</Button>
          </div>
        </section>;
      })}
    </div>
    <Section title={t("Audio diagnostics","Audiostatistik")}>
      <div className="diagnostics">
        <span>{t("DSP time per block","DSP-Zeit je Block")} <strong>{live.dspMs === null ? "—":`${live.dspMs.toFixed(3)} ms`}</strong></span>
        <span>{t("Buffer misses","Pufferfehler")} <strong>{live.xruns}</strong></span>
        <span>{t("Model underrun frames","Fehlende Modellframes")} <strong>{live.modelDrops}</strong></span>
      </div>
    </Section>
  </>;
}
