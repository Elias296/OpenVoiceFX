import { useEffect, useState } from "react";
import { ArrowLeft, ArrowRight, Check, Headphones, Mic, Play, Radio, RefreshCw, Settings2, ShieldCheck } from "lucide-react";
import { useLive } from "../native";
import { useStudio } from "../studio";
import { Button, Dialog, Heading, Level, Section, Select, Toggle } from "../ui";
import type { Devices, Route, Translate } from "../types";

function endpointOptions(items: Devices["inputs"], current: string | null, t: Translate) {
  return <>
    {current && !items.some(x=>x.id===current) && <option value={current}>{t("Previously selected device is unavailable","Zuvor gewähltes Gerät ist nicht verfügbar")}</option>}
    {items.map(item => <option key={item.id} value={item.id}>{item.name}{item.isDefault ? t(" (default)"," (Standard)") : ""}</option>)}
  </>;
}

function DeviceFields({route, update, subset = "all"}:{route:Route;update:(route:Route)=>void;subset?:"all"|"input"|"outputs"}) {
  const { devices,t } = useStudio();
  return <div className="settings-fields">
    {subset!=="outputs" && <Select label={t("Physical microphone","Physisches Mikrofon")} value={route.input??""} onChange={event=>update({...route,input:event.target.value||null})}>
      <option value="">{t("Automatic physical microphone","Physisches Mikrofon automatisch wählen")}</option>{endpointOptions(devices.inputs,route.input,t)}
    </Select>}
    {subset!=="input" && <>
      <Select label={t("Monitoring output","Monitoring-Ausgabe")} value={route.monitor??""} onChange={event=>update({...route,monitor:event.target.value||null})}>
        <option value="">{t("Automatic physical output","Physische Ausgabe automatisch wählen")}</option>{endpointOptions(devices.outputs,route.monitor,t)}
      </Select>
      <Select label={t("Virtual cable playback endpoint","Wiedergabe-Endpunkt des virtuellen Kabels")} value={route.cable??""} onChange={event=>update({...route,cable:event.target.value||null})}>
        <option value="">{t("Disabled","Deaktiviert")}</option>{endpointOptions(devices.outputs,route.cable,t)}
      </Select>
    </>}
  </div>;
}

export function SettingsPage({openSetup}: {openSetup:()=>void}) {
  const { data,t,settings,scan,sync,busy }=useStudio();
  const actual=data.settings;
  const [route,setRoute]=useState(actual.route);
  const [hotkey,setHotkey]=useState(actual.stopHotkey??"");
  useEffect(()=>{setRoute(actual.route); setHotkey(actual.stopHotkey??"");},[actual.route,actual.stopHotkey]);
  return <>
    <Heading title={t("Settings","Einstellungen")}>
      <Button icon={Settings2} onClick={openSetup}>{t("Audio setup","Audio einrichten")}</Button>
    </Heading>
    <Section title={t("Audio devices","Audiogeräte")} actions={<Button icon={RefreshCw} label={t("Refresh devices","Geräte aktualisieren")} onClick={()=>void scan()}/>}>
      <form className="settings-pane" onSubmit={event=>{event.preventDefault(); void settings({...actual,route});}}>
        <DeviceFields route={route} update={setRoute}/>
        <div className="field-grid">
          <Select label={t("Engine sample rate","Abtastrate der Engine")} value={route.sampleRate} onChange={event=>setRoute({...route,sampleRate:+event.target.value})}>
            {[16000,32000,44100,48000,88200,96000].map(rate=><option key={rate} value={rate}>{rate.toLocaleString(actual.language)} Hz</option>)}
          </Select>
          <Select label={t("Requested hardware buffer","Angeforderter Hardwarepuffer")} value={route.bufferSize} onChange={event=>setRoute({...route,bufferSize:+event.target.value})}>
            <option value={0}>{t("Driver default","Treiberstandard")}</option>
            {[64,128,256,512,1024].map(frames=><option key={frames} value={frames}>{frames} {t("frames","Frames")}</option>)}
          </Select>
        </div>
        <div className="form-end"><p>{t("The driver may adjust its callback buffer. Open Audio Setup to test the route.","Der Treiber kann die Puffergröße anpassen. Teste das Routing im Einrichtungsassistenten.")}</p>
          <Button type="submit" tone="primary" disabled={busy}>{t("Apply audio settings","Audioeinstellungen übernehmen")}</Button></div>
      </form>
    </Section>
    <Section title={t("Appearance & language","Darstellung & Sprache")}>
      <div className="settings-pane field-grid">
        <Select label={t("Theme","Design")} value={actual.theme} onChange={event=>void settings({...actual,theme:event.target.value as "dark"|"light"})}>
          <option value="dark">{t("Dark","Dunkel")}</option><option value="light">{t("Light","Hell")}</option>
        </Select>
        <Select label={t("Language","Sprache")} value={actual.language} onChange={event=>void settings({...actual,language:event.target.value as "en"|"de"})}>
          <option value="en">English</option><option value="de">Deutsch</option>
        </Select>
      </div>
    </Section>
    <Section title={t("Windows integration","Windows-Integration")}>
      <div className="settings-pane">
        <Toggle label={t("Minimize to system tray on close","Beim Schließen in den Infobereich minimieren")} checked={actual.tray}
          onChange={()=>void settings({...actual,tray:!actual.tray})}/>
        <Toggle label={t("Start with Windows","Mit Windows starten")} checked={actual.autostart} onChange={()=>void sync("set_autostart",{enabled:!actual.autostart})}/>
        <form className="hotkey-form" onSubmit={event=>{event.preventDefault(); void sync("set_stop_hotkey",{value:hotkey.trim()||null});}}>
          <label className="field"><span>{t("Stop all sounds shortcut","Tastenkürzel zum Stoppen aller Sounds")}</span>
            <input name="stopHotkey" autoComplete="off" maxLength={64} placeholder="Ctrl+Alt+0…" value={hotkey} onChange={event=>setHotkey(event.target.value)}/>
          </label>
          <Button type="submit">{t("Save shortcut","Tastenkürzel speichern")}</Button>
        </form>
      </div>
    </Section>
    <p className="privacy-line"><ShieldCheck size={17} aria-hidden="true"/>{t("Audio is processed locally. Community refresh contacts GitHub only when requested.","Audio wird lokal verarbeitet. Der Community-Katalog kontaktiert GitHub nur auf Abruf.")}</p>
  </>;
}

export function Setup({close}: {close:()=>void}) {
  const { data,devices,t,settings,scan,run,busy }=useStudio();
  const live=useLive();
  const [step,setStep]=useState(0);
  const [route,setRoute]=useState(data.settings.route);
  const pair=devices.cables.find(cable=>cable.playback===route.cable);
  const capture=devices.inputs.find(device=>device.id===pair?.capture)?.name ?? pair?.name;
  const labels=[t("Input","Eingang"),t("Routing","Routing"),t("Test","Test")];
  const titles=[t("Choose your microphone","Mikrofon auswählen"),t("Connect the virtual microphone","Virtuelles Mikrofon verbinden"),t("Test your audio","Audio testen")];
  const apply=async () => settings({...data.settings,route});
  return <Dialog title={t("Audio setup","Audio einrichten")} close={close} closeLabel={t("Close setup","Assistent schließen")}>
    <ol className="wizard-steps">{labels.map((label,index)=><li key={label} aria-current={index===step?"step":undefined}><span>{index<step?<Check size={14} aria-hidden="true"/>:index+1}</span>{label}</li>)}</ol>
    <div className="wizard-body">
      <h3>{titles[step]}</h3>
      {step===0 && <>
        <p>{t("Select the physical microphone that should feed OpenVoiceFX.","Wähle das physische Mikrofon als Quelle für OpenVoiceFX.")}</p>
        <DeviceFields route={route} update={setRoute} subset="input"/>
      </>}
      {step===1 && <>
        <DeviceFields route={route} update={setRoute} subset="outputs"/>
        {devices.cables.length ? <div className="actions">{devices.cables.map(cable=><Button key={cable.playback} icon={Radio} onClick={()=>setRoute({...route,cable:cable.playback})}>
          {t("Use detected cable","Erkanntes Kabel verwenden")} · {cable.name}
        </Button>)}</div> : <div className="setup-callout"><Radio size={18} aria-hidden="true"/><div><strong>{t("VB-CABLE not detected","VB-CABLE wurde nicht gefunden")}</strong>
          <p>{t("Get the signed VB-CABLE driver from vb-audio.com/Cable, install it and refresh audio devices. Classic processing and local preview work with your current devices.","Lade den signierten VB-CABLE-Treiber von vb-audio.com/Cable, installiere ihn und aktualisiere die Liste. Klassische Effekte und lokale Vorschau funktionieren mit den vorhandenen Geräten.")}</p></div></div>}
        <Button icon={RefreshCw} onClick={()=>void scan()}>{t("Refresh devices","Geräte aktualisieren")}</Button>
      </>}
      {step===2 && <>
        <p>{capture ? t(`In Discord, OBS or your target app, choose “${capture}” as the microphone.`,`Wähle „${capture}“ als Mikrofon in Discord, OBS oder der Zielanwendung.`) : route.cable ? t("Select the matching recording endpoint in your target application.","Wähle in der Zielanwendung den passenden Aufnahme-Endpunkt.") : t("You can test the physical microphone now. Add a cable to route audio into other applications.","Du kannst jetzt das physische Mikrofon testen. Für andere Anwendungen brauchst du ein Audiokabel.")}</p>
        <Level value={live.levels[0]} label={t("Test microphone peak","Mikrofon-Testpegel")}/>
        <div className="actions">
          <Button icon={Mic} onClick={()=>void run(live.capturing?"stop_audio":"start_audio")}>{live.capturing?t("Stop mic test","Mikrofontest stoppen"):t("Start mic test","Mikrofontest starten")}</Button>
          <Button icon={Play} disabled={!route.cable} onClick={()=>void run("cable_tone")}>{t("Send test sound to cable","Testton ans Kabel senden")}</Button>
        </div>
        {live.cableOpen && <p className="setup-confirm"><Headphones size={16} aria-hidden="true"/>{t("Playback endpoint is open. Check the recording meter in your target app for signal.","Wiedergabe-Endpunkt ist geöffnet. Prüfe den Aufnahmepegel in deiner Zielanwendung.")}</p>}
      </>}
    </div>
    <div className="dialog-actions">
      <Button icon={ArrowLeft} disabled={!step} onClick={()=>setStep(step-1)}>{t("Back","Zurück")}</Button>
      {step<2 ? <Button tone="primary" icon={ArrowRight} disabled={busy} onClick={async()=>{if(step===0 || await apply()) setStep(step+1);}}>{t("Next","Weiter")}</Button>
        : <Button tone="primary" icon={Check} disabled={busy} onClick={async()=>{
          if(await settings({...data.settings,route,onboardingDone:true})) close();
        }}>{t("Finish setup","Einrichtung abschließen")}</Button>}
    </div>
  </Dialog>;
}
