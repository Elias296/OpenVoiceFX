import { useEffect, useState } from "react";
import { ArrowDownUp, AudioLines, CircleCheck, Mic, Play, Square, Star } from "lucide-react";
import { useStudio } from "../studio";
import { useLive } from "../native";
import { Artwork, Button, categoryName, voiceDescription, voiceName } from "../ui";
import type { Preset } from "../types";

const categories = ["all","characters","timbre","devices","spaces","custom"];
type Placement = "home" | "voices" | "favorites";

export function Featured({ preset }: {preset: Preset}) {
  const { t, run } = useStudio();
  const live = useLive();
  return <section className={`featured ${preset.id === "robot" ? "hero-robot" : ""}`} aria-label={t("Selected voice","Ausgewählte Stimme")}>
    <div className="hero-art"><Artwork preset={preset} hero/></div>
    <div className="hero-grid"/>
    <div className="feature-content">
      <span className="eyebrow">{t("Selected voice","Ausgewählte Stimme")}</span>
      <h2>{voiceName(preset,t)}</h2>
      <p>{voiceDescription(preset,t)}</p>
      <div className="actions">
        <Button tone="primary" icon={live.capturing ? Square : Mic} onClick={() => void run(live.capturing ? "stop_audio" : "start_audio")}>
          {live.capturing ? t("Stop microphone","Mikrofon stoppen") : t("Start microphone","Mikrofon starten")}
        </Button>
        <Button icon={Play} onClick={() => void run("voice_preview",{effects:preset.effects})}>{t("Preview","Vorschau")}</Button>
      </div>
    </div>
  </section>;
}

export function VoiceLibrary({ query, placement }: {query: string; placement: Placement}) {
  const { data, t, sync, run } = useStudio();
  const [category, setCategory] = useState("all");
  const [sort, setSort] = useState<"factory"|"a-z"|"recent">("factory");
  useEffect(() => { setCategory("all"); },[placement]);
  const q = query.trim().toLocaleLowerCase();
  const source = placement === "favorites" ? data.voices.filter(p => data.favorites.includes(p.id)) : data.voices;
  const found = source.filter(p => (category === "all" || p.category === category)
    && `${voiceName(p,t)} ${categoryName(p.category,t)} ${voiceDescription(p,t)}`.toLocaleLowerCase().includes(q));
  if (sort === "a-z") found.sort((a,b) => voiceName(a,t).localeCompare(voiceName(b,t),data.settings.language));
  if (sort === "recent") {
    const positions = new Map(data.recent.map((id,i) => [id,i]));
    found.sort((a,b) => (positions.get(a.id) ?? Infinity) - (positions.get(b.id) ?? Infinity));
  }
  const title = placement === "home" ? t("Voice Library","Stimmenbibliothek") : placement === "voices" ? t("Voice Changer","Stimmen") : t("Favorites","Favoriten");
  const H = placement === "home" ? "h2" : "h1";
  return <section className={`voice-library ${placement === "home" ? "library-home" : ""}`} aria-label={title}>
    <div className="page-heading">
      <div><H>{title}</H>{placement === "voices" && <p>{t("Select a preset to apply it to your microphone.","Wähle ein Preset für dein Mikrofon.")}</p>}</div>
    </div>
    <div className="library-toolbar">
      <div className="chips" aria-label={t("Voice categories","Stimmenkategorien")}>
        {categories.filter(id => id !== "custom" || source.some(x => x.category === id)).map(id => {
          const label = id === "all" ? t("All Voices","Alle Stimmen") : categoryName(id,t);
          return <button key={id} type="button" className="chip" aria-pressed={category === id} onClick={() => setCategory(id)}>
            {label}{id === "all" && <span>{source.length}</span>}
          </button>;
        })}
      </div>
      <label className="sorter"><ArrowDownUp aria-hidden="true" size={15}/><select aria-label={t("Sort voices","Stimmen sortieren")} value={sort} onChange={event => setSort(event.target.value as typeof sort)}>
        <option value="factory">{t("Default","Standard")}</option><option value="a-z">A–Z</option><option value="recent">{t("Recent","Zuletzt")}</option>
      </select></label>
    </div>
    {found.length ? <div className="voice-grid">
      {found.map((preset,index) => {
        const name = voiceName(preset,t);
        const selected = preset.id === data.settings.selectedVoice;
        const favorite = data.favorites.includes(preset.id);
        return <article className={`voice-card ${selected ? "voice-selected" : ""}`} key={preset.id}>
          <button type="button" className="voice-art-button" aria-label={t(`Select ${name}`,`${name} auswählen`)} aria-pressed={selected}
            onClick={() => void sync("select_voice",{id:preset.id})}><Artwork preset={preset} lazy={index>5}/></button>
          <Button className="card-star" tone="quiet" icon={Star} aria-pressed={favorite} label={t(`Favorite ${name}`,`${name} als Favorit`)} onClick={() => void sync("toggle_favorite",{id:preset.id})}/>
          <div className="voice-body">
            <h3>{name}</h3>
            <p>{categoryName(preset.category,t)}</p>
            <div className="voice-card-actions">
              <Button icon={Play} label={t(`Preview ${name}`,`Vorschau für ${name}`)} onClick={() => void run("voice_preview",{effects:preset.effects})}/>
              {selected && <span className="selected-label"><CircleCheck size={13} aria-hidden="true"/>{t("Selected","Ausgewählt")}</span>}
            </div>
          </div>
        </article>;
      })}
    </div> : <div className="empty panel"><AudioLines aria-hidden="true" size={27}/><h2>{t("No voices found","Keine Stimmen gefunden")}</h2><p>{placement === "favorites"
      ? t("Use the star on a voice card to save it here.","Markiere eine Stimme mit dem Stern, um sie hier zu speichern.")
      : t("Try another search or category.","Wähle einen anderen Suchbegriff oder Filter.")}</p></div>}
  </section>;
}
