import { useEffect, useState } from "react";
import { AudioLines, Download, Mic, Play, Plus, Repeat, Save, Square, Star, Trash2, Upload } from "lucide-react";
import { useStudio } from "../studio";
import { useLive } from "../native";
import { Button, Dialog, Heading, Range, Section, Toggle, Wave, formatTime } from "../ui";
import type { Sound } from "../types";

export function Soundboard({query}: {query:string}) {
  const { data,t,sync,run,report }=useStudio();
  const live=useLive();
  const [category,setCategory]=useState("all");
  const [editor,setEditor]=useState<string|null>(null);
  const [record,setRecord]=useState(false);
  const [recordName,setRecordName]=useState("");
  const [remove,setRemove]=useState<Sound|null>(null);
  const selected=data.sounds.find(s=>s.id===editor);
  const q=query.trim().toLocaleLowerCase();
  const categories=[...new Set(data.sounds.map(s=>s.category))];
  const visible=data.sounds.filter(sound => (category==="all" || (category==="starred" ? sound.favorite : sound.category===category)) && `${sound.name} ${sound.category}`.toLocaleLowerCase().includes(q));
  return <>
    <Heading title="Soundboard" note={t("Play clips locally or send them through the virtual microphone.","Spiele Sounds lokal ab oder leite sie an das virtuelle Mikrofon.")}>
      <Button icon={Square} disabled={!live.playing.length} onClick={()=>void run("stop_sounds")}>{t("Stop all","Alle stoppen")}</Button>
      <Button icon={Mic} onClick={()=>{setRecordName("");setRecord(true);}}>{t("Record","Aufnehmen")}</Button>
      <Button icon={Plus} tone="primary" onClick={()=>void sync("import_sounds")}>{t("Add sounds","Sounds hinzufügen")}</Button>
    </Heading>
    <Section title={t("Sound library","Sound-Bibliothek")} actions={<>
      <Button icon={Upload} label={t("Import soundboard","Soundboard importieren")} onClick={()=>void sync("import_board")}/>
      <Button icon={Download} label={t("Export soundboard","Soundboard exportieren")} onClick={()=>void run<boolean>("export_board",undefined,done=>{if(done) report(t("Soundboard exported.","Soundboard exportiert."));})}/>
    </>}>
      <div className="chips board-chips">
        <button type="button" className="chip" aria-pressed={category==="all"} onClick={()=>setCategory("all")}>{t("All sounds","Alle Sounds")} <span>{data.sounds.length}</span></button>
        <button type="button" className="chip" aria-pressed={category==="starred"} onClick={()=>setCategory("starred")}><Star size={14} aria-hidden="true"/>{t("Favorites","Favoriten")}</button>
        {categories.map(name=><button type="button" key={name} className="chip" aria-pressed={category===name} onClick={()=>setCategory(name)}>{name}</button>)}
      </div>
      {visible.length ? <div className="table-scroll"><table className="asset-table">
        <thead><tr><th scope="col">{t("Play","Start")}</th><th scope="col">{t("Name","Name")}</th><th scope="col">{t("Duration","Dauer")}</th><th scope="col">{t("Shortcut","Tastenkürzel")}</th><th scope="col">{t("Loop","Loop")}</th><th scope="col">{t("Favorite","Favorit")}</th></tr></thead>
        <tbody>
          {visible.map(sound=>{
            const playing=live.playing.includes(sound.id);
            return <tr key={sound.id} className={selected?.id===sound.id?"row-active":""}>
              <td><Button icon={playing?Square:Play} tone={playing?"primary":"quiet"} label={playing?t(`Stop ${sound.name}`,`${sound.name} stoppen`):t(`Play ${sound.name}`,`${sound.name} abspielen`)} onClick={()=>void run(playing?"stop_sound":"play_sound",{id:sound.id})}/></td>
              <th scope="row"><button type="button" className="table-name" onClick={()=>setEditor(sound.id)} aria-expanded={selected?.id===sound.id}><strong>{sound.name}</strong><small>{sound.category}</small></button></th>
              <td className="numeric">{formatTime(sound.endMs-sound.startMs,data.settings.language)}</td>
              <td>{sound.hotkey ? <kbd>{sound.hotkey}</kbd> : "—"}</td>
              <td><Button icon={Repeat} tone="quiet" aria-pressed={sound.looped} label={t(`Loop ${sound.name}`,`${sound.name} wiederholen`)} onClick={()=>void sync("edit_sound",{sound:{...sound,looped:!sound.looped}})}/></td>
              <td><Button icon={Star} tone="quiet" aria-pressed={sound.favorite} label={t(`Favorite ${sound.name}`,`${sound.name} als Favorit`)} onClick={()=>void sync("edit_sound",{sound:{...sound,favorite:!sound.favorite}})}/></td>
            </tr>;
          })}
        </tbody>
      </table></div> : <div className="empty"><AudioLines aria-hidden="true" size={24}/><p>{t("No sounds match this view.","Keine Sounds für diese Auswahl.")}</p></div>}
      <div className="drop-note"><Plus aria-hidden="true" size={16}/>{t("Drop WAV, MP3, OGG Vorbis, FLAC or OpenVoiceFX board files here.","WAV-, MP3-, OGG-Vorbis-, FLAC- oder OpenVoiceFX-Board-Dateien hierher ziehen.")}</div>
    </Section>
    {selected && <SoundEditor key={selected.id} source={selected} remove={()=>setRemove(selected)}/>}
    {record && <Dialog title={t("Record a sound","Sound aufnehmen")} closeLabel={t("Close","Schließen")} close={()=>{
      if(live.recording) void run("record_cancel"); setRecord(false);
    }}>
      <form className="dialog-form" onSubmit={async event=>{
        event.preventDefault();
        if(live.recording){if (await sync("record_save",{name:recordName.trim()})) setRecord(false);}
        else await run("record_begin");
      }}>
        <label className="field"><span>{t("Recording name","Name der Aufnahme")}</span><input maxLength={100} name="recording" autoComplete="off" required={live.recording} value={recordName} onChange={event=>setRecordName(event.target.value)}/></label>
        <p>{live.recording ? t("Recording microphone audio in memory.","Mikrofonton wird im Arbeitsspeicher aufgenommen.") : t("The microphone starts when you begin recording.","Das Mikrofon startet, wenn du die Aufnahme beginnst.")}</p>
        <div className="record-meter"><span className={live.recording?"recording-dot":""}/><strong className="numeric">{formatTime(live.recordingMs,data.settings.language)}</strong></div>
        <div className="dialog-actions"><Button onClick={()=>{if(live.recording) void run("record_cancel"); setRecord(false);}}>{t("Discard","Verwerfen")}</Button>
          <Button icon={live.recording?Save:Mic} tone="primary" type="submit">{live.recording?t("Save recording","Aufnahme speichern"):t("Start recording","Aufnahme starten")}</Button></div>
      </form>
    </Dialog>}
    {remove && <Dialog title={t("Delete sound?","Sound löschen?")} closeLabel={t("Close","Schließen")} close={()=>setRemove(null)}>
      <p>{remove.name}</p><div className="dialog-actions"><Button onClick={()=>setRemove(null)}>{t("Cancel","Abbrechen")}</Button>
        <Button tone="danger" onClick={async()=>{if(await sync("remove_sound",{id:remove.id})) {setEditor(null);setRemove(null);}}}>{t("Delete sound","Sound löschen")}</Button></div>
    </Dialog>}
  </>;
}

function SoundEditor({source,remove}: {source:Sound;remove:()=>void}) {
  const { t,sync,run,data,report }=useStudio();
  const [sound,setSound]=useState(source);
  const [wave,setWave]=useState<number[]>([]);
  useEffect(()=>{setSound(source);},[source]);
  useEffect(()=>{
    let mounted=true;
    void run<number[]>("sound_wave",{id:source.id},values=>{if(mounted) setWave(values);});
    return ()=>{mounted=false;};
  },[run,source.id]);
  const patch=(part:Partial<Sound>)=>setSound(old=>({...old,...part}));
  const timing=[
    ["startMs",t("Trim start","Schnittbeginn")],["endMs",t("Trim end","Schnittende")],
    ["fadeInMs",t("Fade in","Einblenden")],["fadeOutMs",t("Fade out","Ausblenden")]
  ] as const;
  return <Section title={t("Sound editor","Sound-Editor")} actions={<Button icon={Trash2} tone="quiet" label={t("Delete sound","Sound löschen")} onClick={remove}/>}>
    <form className="sound-editor" onSubmit={event=>{
      event.preventDefault();
      void sync("edit_sound",{sound}).then(result=>{if(result) report(t("Sound settings saved.","Sound-Einstellungen gespeichert."));});
    }}>
      <div className="editor-wave"><Wave values={wave} envelope label={t("Recorded sound envelope","Hüllkurve des Sounds")}/></div>
      <div className="field-grid">
        <label className="field"><span>{t("Sound name","Soundname")}</span><input name="name" autoComplete="off" required maxLength={100} value={sound.name} onChange={event=>patch({name:event.target.value})}/></label>
        <label className="field"><span>{t("Category","Kategorie")}</span><input name="category" autoComplete="off" required maxLength={64} value={sound.category} onChange={event=>patch({category:event.target.value})}/></label>
        <label className="field"><span>{t("Global shortcut","Globales Tastenkürzel")}</span><input name="hotkey" autoComplete="off" placeholder="Ctrl+Alt+1…" maxLength={64} value={sound.hotkey??""} onChange={event=>patch({hotkey:event.target.value||null})}/></label>
        <label className="field"><span>{t("License","Lizenz")}</span><input name="license" autoComplete="off" required maxLength={64} value={sound.license} onChange={event=>patch({license:event.target.value})}/></label>
        {timing.map(([key,label])=><label key={key} className="field"><span>{label} (ms)</span><input name={key} type="number" min={0} max={sound.durationMs} step={1} required value={Number.isNaN(sound[key])?"":sound[key]} onChange={event=>patch({[key]:event.target.valueAsNumber})}/></label>)}
      </div>
      <Range label={t("Volume","Lautstärke")} min={0} max={150} value={Math.round(sound.volume*100)} unit="%" onChange={value=>patch({volume:value/100})}/>
      <div className="editor-footer">
        <div className="actions">
          <Toggle label={t("Local output","Lokale Ausgabe")} checked={sound.local} onChange={()=>patch({local:!sound.local})}/>
          <Toggle label={t("Virtual microphone","Virtuelles Mikrofon")} checked={sound.cable} onChange={()=>patch({cable:!sound.cable})}/>
        </div>
        <span className="numeric">{formatTime(sound.durationMs,data.settings.language)}</span>
        <Button type="submit" tone="primary" icon={Save}>{t("Save sound","Sound speichern")}</Button>
      </div>
    </form>
  </Section>;
}
