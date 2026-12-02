import { useEffect, useState } from "react";
import { AudioLines, Cpu, HardDrive, Plus, Sparkles } from "lucide-react";
import { useStudio } from "../studio";
import { useLive } from "../native";
import { Button, Dialog, Heading, Range, Section, Select } from "../ui";
import type { AiSettings, Model } from "../types";

export function AiPage({query}: {query:string}) {
  const {data,t,run,sync,reload,report,busy}=useStudio();
  const live=useLive();
  const [draft,setDraft]=useState(data.settings.ai);
  const [importing,setImporting]=useState(false);
  const [name,setName]=useState("");
  const [license,setLicense]=useState("");
  const [authorized,setAuthorized]=useState(false);
  useEffect(()=>{setDraft(data.settings.ai);},[data.settings.ai]);
  const filtered=data.models.filter(model=>model.name.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()));
  const changed=JSON.stringify(draft)!==JSON.stringify(data.settings.ai);
  return <>
    <Heading title={t("AI Voices","KI-Stimmen")} note={t("Run compatible voice-conversion models on this computer.","Führe kompatible Stimmenmodelle auf diesem Computer aus.")}>
      <Button icon={Plus} tone="primary" disabled={!data.runtimeAvailable} onClick={()=>{setName("");setLicense("");setAuthorized(false);setImporting(true);}}>{t("Import ONNX model","ONNX-Modell importieren")}</Button>
    </Heading>
    <div className="engine-cards">
      <div className="engine-card panel"><Cpu aria-hidden="true" size={23}/><div><strong>{t("Local runtime","Lokale Laufzeit")}</strong><span>{data.runtimeAvailable ? t("ONNX Runtime available","ONNX Runtime verfügbar") : t("ONNX Runtime unavailable","ONNX Runtime fehlt")}</span></div></div>
      <div className="engine-card panel"><Sparkles aria-hidden="true" size={23}/><div><strong>{t("Execution provider","Inferenz-Backend")}</strong><span>{live.provider?.toUpperCase() ?? (live.aiEnabled ? t("Ready when audio starts","Bereit beim Audiostart") : t("Inactive","Inaktiv"))}</span></div></div>
    </div>
    {!data.runtimeAvailable && <p className="setup-callout"><HardDrive aria-hidden="true" size={19}/>{t("Install the optional ONNX Runtime from the Windows guide, then restart OpenVoiceFX.","Installiere die optionale ONNX Runtime aus der Windows-Anleitung und starte OpenVoiceFX neu.")}</p>}
    <Section title={t("Model controls","Modelleinstellungen")}>
      <form className="settings-pane" onSubmit={event=>{
        event.preventDefault();
        void sync("ai_enable",{enabled:!live.aiEnabled||changed,settings:draft});
      }}>
        <div className="field-grid">
          <Select label={t("Voice model","Stimmenmodell")} value={draft.id} onChange={event=>setDraft({...draft,id:event.target.value})}>
            {data.models.map(model=><option value={model.id} key={model.id}>{model.name}</option>)}
          </Select>
          <Select label={t("Hardware","Hardware")} value={draft.device} onChange={event=>setDraft({...draft,device:event.target.value as AiSettings["device"]})}>
            <option value="auto">{t("Auto (CUDA with CPU fallback)","Auto (CUDA mit CPU-Fallback)")}</option><option value="cpu">CPU</option>
          </Select>
        </div>
        <Select label={t("Inference quality","Inferenzqualität")} value={draft.quality} onChange={event=>setDraft({...draft,quality:event.target.value as AiSettings["quality"]})}>
          <option value="fast">{t("Low latency","Geringe Latenz")} · 512</option><option value="balanced">{t("Balanced","Ausgewogen")} · 1024</option>
          <option value="smooth">{t("Long context","Langer Kontext")} · 2048</option>
        </Select>
        <Range label={t("Pitch adjustment","Tonhöhenkorrektur")} value={draft.pitch} min={-18} max={18} step={0.1} unit={t("st","Ht")} onChange={pitch=>setDraft({...draft,pitch})}/>
        <div className="form-end">
          <p>{t("Waveform v1 · 16 kHz · float32 mono","Waveform v1 · 16 kHz · Float32 mono")}</p>
          {live.aiEnabled && changed && <Button onClick={()=>void sync("ai_enable",{enabled:false,settings:draft})}>{t("Disable model","Modell deaktivieren")}</Button>}
          <Button type="submit" tone="primary" icon={AudioLines} disabled={busy||!data.runtimeAvailable}>
            {live.aiEnabled ? changed?t("Apply model settings","Modelleinstellungen übernehmen"):t("Disable model","Modell deaktivieren") : t("Enable model","Modell aktivieren")}
          </Button>
        </div>
      </form>
    </Section>
    <Section title={t("Local models","Lokale Modelle")}>
      <div className="model-list">
        {filtered.map(model=><div key={model.id}><Sparkles size={18} aria-hidden="true"/><div><strong>{model.name}</strong><p>{model.license}{model.id==="graphite" ? t(" · Original synthetic timbre"," · Eigene synthetische Klangfarbe") : ""}</p></div>
          <Button onClick={()=>setDraft({...draft,id:model.id})} disabled={draft.id===model.id}>{draft.id===model.id?t("Selected","Ausgewählt"):t("Select","Auswählen")}</Button></div>)}
        {!filtered.length && <p className="empty-note">{t("No model matches your search.","Kein Modell entspricht deiner Suche.")}</p>}
      </div>
    </Section>
    {importing && <Dialog title={t("Import a local ONNX model","Lokales ONNX-Modell importieren")} close={()=>setImporting(false)} closeLabel={t("Close","Schließen")}>
      <form className="dialog-form" onSubmit={async event=>{
        event.preventDefault();
        const result=await run<Model|null>("import_model",{name:name.trim(),license:license.trim(),authorized});
        if(result) {await reload();setDraft({...data.settings.ai,id:result.id});setImporting(false);report(t("Model validated and imported.","Modell geprüft und importiert."));}
      }}>
        <label className="field"><span>{t("Model name","Modellname")}</span><input name="modelName" required autoComplete="off" maxLength={100} value={name} onChange={event=>setName(event.target.value)}/></label>
        <label className="field"><span>{t("Model license","Modelllizenz")}</span><input name="license" required autoComplete="off" maxLength={100} value={license} onChange={event=>setLicense(event.target.value)}/></label>
        <label className="checkbox"><input type="checkbox" required checked={authorized} onChange={event=>setAuthorized(event.target.checked)}/>{t("I have permission to use this model and voice.","Ich darf dieses Modell und diese Stimme verwenden.")}</label>
        <div className="dialog-actions"><Button type="submit" tone="primary" disabled={busy||!authorized}>{t("Choose ONNX file","ONNX-Datei auswählen")}</Button></div>
      </form>
    </Dialog>}
  </>;
}
