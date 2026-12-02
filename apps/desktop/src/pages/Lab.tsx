import { useEffect, useRef, useState } from "react";
import { ArrowDown, ArrowUp, AudioLines, Copy, Download, GripVertical, Play, Plus, Save, Trash2, Upload } from "lucide-react";
import { useStudio } from "../studio";
import { Button, Dialog, Heading, Range, Section, Select, Toggle, voiceName } from "../ui";
import type { Effect, EffectInfo, Preset } from "../types";

export function reorder<T>(items: readonly T[], from: number, to: number) {
  if (!Number.isInteger(from) || !Number.isInteger(to) || from < 0 || to < 0 || from >= items.length || to >= items.length || to === from) return [...items];
  const next = [...items];
  const [item] = next.splice(from,1);
  next.splice(to,0,item);
  return next;
}

function blank(): Preset {
  return { schema:1,id:"draft",name:"",nameDe:"",category:"custom",description:"Custom Voice Lab preset.",descriptionDe:"Eigenes Voice-Lab-Preset.",license:"MIT",version:"1.0.0",effects:[] };
}
function added(effect: EffectInfo): Effect {
  const values: Effect["values"] = [0,0,0,0];
  effect.parameters.forEach((p,index)=> {values[index]=p.default;});
  return { kind:effect.kind, enabled:true, values };
}

export function VoiceLab() {
  const { data,t,run,sync,reload,report,busy } = useStudio();
  const active = data.voices.find(x => x.id === data.settings.selectedVoice);
  const [draft,setDraft] = useState<Preset>(() => active ?? blank());
  const [effectIndex,setEffectIndex] = useState(0);
  const [audition,setAudition] = useState(false);
  const [remove,setRemove] = useState(false);
  const [effectType,setEffectType] = useState("pitch");
  const dragging = useRef<number | null>(null);
  const activeAudition = useRef(false);

  useEffect(() => () => {
    if (activeAudition.current) void run("draft_voice",{effects:null});
  },[run]);

  const stored = draft.category === "custom" && data.voices.some(x => x.id === draft.id);
  const effect = draft.effects[effectIndex];
  const effectMeta = data.effects.find(item => item.kind === effect?.kind);
  const effectLabel = (kind: string) => {
    const info = data.effects.find(item => item.kind === kind);
    return info ? t(info.name,info.de) : kind;
  };
  const draftTitle = t(draft.name,draft.nameDe);
  const commitEffects = (effects: Effect[]) => { if (activeAudition.current) void run("draft_voice",{effects}); };
  function updateEffects(effects: Effect[],index = effectIndex, commit = true) {
    setDraft(old => ({...old,effects}));
    setEffectIndex(Math.max(0,Math.min(index,effects.length-1)));
    if (commit) commitEffects(effects);
  }
  function load(preset: Preset) { setDraft(preset); setEffectIndex(0); commitEffects(preset.effects); }
  function change(index: number, next: Effect, commit = true) {
    updateEffects(draft.effects.map((effect,i) => i === index ? next : effect),index,commit);
  }
  async function save(copy = false) {
    const name = draftTitle.trim();
    if (!name) { report(t("Enter a name for your voice.","Gib deiner Stimme einen Namen."),true); return; }
    const preset: Preset = {...draft,name:draft.name.trim() || name,nameDe:draft.nameDe.trim() || name};
    const result = await run<Preset>("save_voice",{preset,replace:!copy && stored ? draft.id : null});
    if (result) { load(result); void reload(); report(t("Voice saved.","Stimme gespeichert.")); }
  }
  function exportVoice() {
    const name = draftTitle.trim();
    if (!name) { report(t("Enter a name before exporting.","Gib vor dem Export einen Namen ein."),true); return; }
    void run<boolean>("export_voice",{preset:{...draft,name:draft.name || name,nameDe:draft.nameDe || name}},done => {
      if (done) report(t("Voice exported.","Stimme exportiert."));
    });
  }
  function apply() {
    if (!stored) return;
    if (activeAudition.current) { activeAudition.current = false; setAudition(false); }
    void sync("select_voice",{id:draft.id});
  }
  return <>
    <Heading title="Voice Lab" note={t("Build a voice by stacking and tuning effects.","Erstelle eine Stimme aus einer frei sortierbaren Effektkette.")}>
      <Button icon={Upload} onClick={() => void run<Preset|null>("import_voice",undefined,preset => {if (preset) {load(preset); void reload();}})}>{t("Import","Importieren")}</Button>
      <Button icon={Download} onClick={exportVoice}>{t("Export","Exportieren")}</Button>
    </Heading>
    <div className="lab-fields panel">
      <Select label={t("Load voice","Stimme laden")} value={data.voices.some(voice => voice.id === draft.id) ? draft.id : ""} onChange={event => {
        const preset = data.voices.find(item=>item.id === event.target.value);
        if (preset) load(preset);
      }}>
        <option value="" disabled>{t("Unsaved voice","Ungespeicherte Stimme")}</option>
        {data.voices.map(voice => <option value={voice.id} key={voice.id}>{voiceName(voice,t)}</option>)}
      </Select>
      <label className="field"><span>{t("Preset name","Preset-Name")}</span><input name="name" autoComplete="off" maxLength={80}
        value={draftTitle} onChange={event => setDraft({...draft,name:event.currentTarget.value,nameDe:event.currentTarget.value})}/></label>
      <div className="actions">
        <Button icon={Plus} label={t("New voice","Neue Stimme")} onClick={() => load(blank())}/>
        <Button icon={Copy} label={t("Duplicate voice","Stimme duplizieren")} disabled={!draftTitle.trim()} onClick={() => void save(true)}/>
        {stored && <Button icon={Trash2} label={t("Delete voice","Stimme löschen")} onClick={() => setRemove(true)}/>}
        <Button tone="primary" icon={Save} disabled={busy} onClick={() => void save()}>{t("Save","Speichern")}</Button>
      </div>
    </div>
    <div className="lab-grid">
      <Section title={t("Effect chain","Effektkette")}>
        {draft.effects.length ? <ol className="chain-list">
          {draft.effects.map((item,index) => <li key={index} className={index===effectIndex?"chain-current":""} draggable
            onDragStart={event => {dragging.current=index;event.dataTransfer.effectAllowed="move";event.dataTransfer.setData("text/plain",String(index));}}
            onDragEnd={() => {dragging.current=null;}}
            onDragOver={event => { if (dragging.current!==null) event.preventDefault(); }}
            onDrop={event => {event.preventDefault(); if(dragging.current!==null) updateEffects(reorder(draft.effects,dragging.current,index),index); dragging.current=null;}}>
            <GripVertical className="grab" size={16} aria-hidden="true"/>
            <button type="button" className="effect-name" aria-pressed={index===effectIndex} onClick={() => setEffectIndex(index)}>{effectLabel(item.kind)}</button>
            <Toggle label={t("Active","Aktiv")} checked={item.enabled} onChange={() => change(index,{...item,enabled:!item.enabled})}/>
            <div className="chain-move">
              <Button icon={ArrowUp} tone="quiet" label={t(`Move ${effectLabel(item.kind)} up`,`${effectLabel(item.kind)} nach oben`)} disabled={index===0} onClick={() => updateEffects(reorder(draft.effects,index,index-1),index-1)}/>
              <Button icon={ArrowDown} tone="quiet" label={t(`Move ${effectLabel(item.kind)} down`,`${effectLabel(item.kind)} nach unten`)} disabled={index===draft.effects.length-1} onClick={() => updateEffects(reorder(draft.effects,index,index+1),index+1)}/>
              <Button icon={Trash2} tone="quiet" label={t(`Remove ${effectLabel(item.kind)}`,`${effectLabel(item.kind)} entfernen`)} onClick={() => updateEffects(draft.effects.filter((_,i)=>i!==index))}/>
            </div>
          </li>)}
        </ol> : <p className="empty-note">{t("Add your first effect to begin.","Füge deinen ersten Effekt hinzu.")}</p>}
        <div className="effect-add">
          <Select label={t("Effect type","Effekttyp")} value={effectType} onChange={event=>setEffectType(event.target.value)}>
            {data.effects.map(info=><option key={info.kind} value={info.kind}>{t(info.name,info.de)}</option>)}
          </Select>
          <Button icon={Plus} disabled={!data.effects.length || draft.effects.length>=32} onClick={() => {
            const info=data.effects.find(x=>x.kind===effectType);
            if(info) updateEffects([...draft.effects,added(info)],draft.effects.length);
          }}>{t("Add effect","Effekt hinzufügen")}</Button>
        </div>
      </Section>
      <Section title={effect ? effectLabel(effect.kind) : t("Parameters","Parameter")}>
        {effect && effectMeta ? <div className="parameters">
          {effectMeta.parameters.map((param,index) => <Range key={param.name} label={t(param.name,param.de)} value={effect.values[index]} min={param.min} max={param.max}
            step={param.step} unit={param.unit}
            onChange={value => {
              const values: Effect["values"] = [...effect.values];
              values[index]=value;
              change(effectIndex,{...effect,values},false);
            }}
            onCommit={value => {
              const values: Effect["values"] = [...effect.values];
              values[index]=value;
              change(effectIndex,{...effect,values});
            }}/>)}
          <Button onClick={() => change(effectIndex,{...added(effectMeta),enabled:effect.enabled})}>{t("Reset parameters","Parameter zurücksetzen")}</Button>
        </div> : <p className="empty-note">{t("Select an effect to edit its parameters.","Wähle einen Effekt, um seine Parameter zu bearbeiten.")}</p>}
      </Section>
    </div>
    <Section title={t("Audition","Hörprobe")} actions={<AudioLines size={18} aria-hidden="true"/>}>
      <div className="lab-audition">
        <Button icon={Play} onClick={() => void run("voice_preview",{effects:draft.effects})}>{t("Play preview","Vorschau abspielen")}</Button>
        <Toggle label={t("Use draft on microphone","Entwurf am Mikrofon verwenden")} checked={audition} onChange={() => {
          void run("draft_voice",{effects:audition ? null : draft.effects},() => {activeAudition.current=!audition; setAudition(!audition);});
        }}/>
        <Button disabled={!stored} onClick={apply}>{t("Use saved voice","Gespeicherte Stimme verwenden")}</Button>
      </div>
    </Section>
    {remove && <Dialog title={t("Delete saved voice?","Gespeicherte Stimme löschen?")} close={() => setRemove(false)} closeLabel={t("Close","Schließen")}>
      <p>{draftTitle}</p><div className="dialog-actions"><Button onClick={() => setRemove(false)}>{t("Cancel","Abbrechen")}</Button>
        <Button tone="danger" onClick={async () => {if(await sync("remove_voice",{id:draft.id})) {load(blank());setRemove(false);}}}>{t("Delete voice","Stimme löschen")}</Button></div>
    </Dialog>}
  </>;
}
