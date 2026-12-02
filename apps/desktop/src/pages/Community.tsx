import { useEffect, useState } from "react";
import { CircleCheck, Download, Globe2, Play, RefreshCw, Upload } from "lucide-react";
import { useStudio } from "../studio";
import { Button, Heading, Section, voiceDescription, voiceName } from "../ui";
import type { CatalogResponse, Preset } from "../types";

export function Community({query}: {query:string}) {
  const {data,t,run,sync,reload,report,busy}=useStudio();
  const [source,setSource]=useState<CatalogResponse|null>(null);
  useEffect(()=>{ void run<CatalogResponse>("community_catalog",{refresh:false},setSource); },[run]);
  const q=query.trim().toLocaleLowerCase();
  const voices=(source?.catalog.voices??[]).filter(preset=>`${voiceName(preset,t)} ${voiceDescription(preset,t)}`.toLocaleLowerCase().includes(q));
  const boards=(source?.catalog.boards??[]).filter(board=>board.name.toLocaleLowerCase().includes(q));
  const selected=data.voices.find(p=>p.id===data.settings.selectedVoice);
  return <>
    <Heading title={t("Community Library","Community-Bibliothek")} note={t("Browse preset and soundboard packages from the public GitHub catalog.","Durchsuche Presets und Soundboards im öffentlichen GitHub-Katalog.")}>
      <Button icon={Upload} onClick={()=>void run<Preset|null>("import_voice",undefined,preset=>{if(preset){void reload();report(t("Voice imported.","Stimme importiert."));}})}>{t("Import voice","Stimme importieren")}</Button>
      <Button icon={RefreshCw} tone="primary" disabled={busy} onClick={()=>void run<CatalogResponse>("community_catalog",{refresh:true},setSource)}>{t("Refresh catalog","Katalog aktualisieren")}</Button>
    </Heading>
    <Section title={t("Voice presets","Stimmen-Presets")} actions={<span className="catalog-source"><Globe2 size={16} aria-hidden="true"/>{source?.online?t("GitHub catalog","GitHub-Katalog"):t("Local catalog","Lokaler Katalog")}</span>}>
      {voices.length ? <div className="table-scroll"><table className="asset-table community-table">
        <thead><tr><th scope="col">{t("Voice","Stimme")}</th><th scope="col">{t("Version","Version")}</th><th scope="col">{t("License","Lizenz")}</th><th scope="col">{t("Compatibility","Kompatibilität")}</th><th scope="col">{t("Actions","Aktionen")}</th></tr></thead>
        <tbody>
          {voices.map(preset=><tr key={preset.id}>
            <th scope="row"><strong>{voiceName(preset,t)}</strong><small>{voiceDescription(preset,t)}</small></th><td className="numeric">{preset.version}</td><td>{preset.license}</td>
            <td><span className="compatible"><CircleCheck size={15} aria-hidden="true"/>{t("Compatible","Kompatibel")}</span></td>
            <td><div className="actions"><Button icon={Play} label={t(`Preview ${voiceName(preset,t)}`,`Vorschau für ${voiceName(preset,t)}`)} onClick={()=>void run("voice_preview",{effects:preset.effects})}/>
              <Button icon={Download} onClick={()=>void run<Preset>("install_voice",{id:preset.id},()=>{void reload();report(t("Voice added to your library.","Stimme zur Bibliothek hinzugefügt."));})}>{t("Add","Hinzufügen")}</Button></div></td>
          </tr>)}
        </tbody>
      </table></div> : <p className="empty-note">{source?t("No matching presets.","Keine passenden Presets."):t("Loading catalog…","Katalog wird geladen…")}</p>}
    </Section>
    <Section title={t("Soundboards","Soundboards")} actions={<Button icon={Upload} onClick={()=>void sync("import_board")}>{t("Import board","Soundboard importieren")}</Button>}>
      <div className="model-list">
        {boards.map(board=><div key={board.id}><Globe2 size={18} aria-hidden="true"/><div><strong>{board.name}</strong><p>{board.license} · {board.version}</p></div>
          <Button icon={Download} onClick={()=>void sync("install_board",{id:board.id}).then(result=>{if(result) report(t("Soundboard added.","Soundboard hinzugefügt."));})}>{t("Add sounds","Sounds hinzufügen")}</Button></div>)}
        {!boards.length && <p className="empty-note">{t("No matching soundboards.","Keine passenden Soundboards.")}</p>}
      </div>
    </Section>
    <Section title={t("Share a preset","Preset teilen")}>
      <div className="form-end community-export"><p>{t("Export the selected voice and submit the package with its license as a GitHub pull request.","Exportiere die gewählte Stimme und reiche das Paket mit seiner Lizenz als Pull Request auf GitHub ein.")}</p>
        <Button icon={Download} disabled={!selected} onClick={()=>selected&&void run<boolean>("export_voice",{preset:selected},done=>{if(done) report(t("Voice exported.","Stimme exportiert."));})}>{t("Export selected voice","Ausgewählte Stimme exportieren")}</Button></div>
    </Section>
  </>;
}
