import { FormEvent, useCallback, useEffect, useState } from "react";
import { api } from "../api";
import { DEFAULT_VOICE_SETTINGS, MEMORY_KINDS, type CompanionProfile, type MemoryItem, type MemoryKind, type MemoryState, type Relationship, type VoiceSettings } from "../companion/contract";
import { VoiceConversation } from "./VoiceConversation";
import { VoiceSettingsSection } from "./VoiceSettings";

const makeProfile = (): CompanionProfile => ({ name: "Alex", backstory: null, relationship: "friend", traits: ["gentle", "thoughtful"], affection: "medium", style: "warm", nicknames: [], interests: [], conversation: { reply_length: "medium", use_emoji: true } });
const labels: Record<MemoryKind, string> = { name: "Prénom", preference: "Préférence", interest: "Centre d’intérêt", habit: "Habitude", topic: "Sujet", goal: "Objectif", relational_preference: "Préférence relationnelle" };
const RELATIONSHIPS: Array<[Relationship, string]> = [["friend", "Amical"], ["confidant", "Confident"], ["neutral", "Assistante neutre"], ["affectionate", "Affectueux · adulte"], ["romantic", "Romantique · adulte"]];

function companionId(): string {
  const url = new URL(window.location.href);
  const present = url.searchParams.get("companionId");
  if (present) return present;
  const id = crypto.randomUUID();
  url.searchParams.set("companionId", id);
  history.replaceState(null, "", url);
  return id;
}

export function Companion() {
  const [id] = useState(companionId);
  const [profile, setProfile] = useState(makeProfile);
  const [memory, setMemory] = useState<MemoryState>({ settings: { enabled: false, allowed_kinds: [...MEMORY_KINDS] }, items: [] });
  const [voice, setVoice] = useState<VoiceSettings>(DEFAULT_VOICE_SETTINGS);
  const [draft, setDraft] = useState("");
  const [kind, setKind] = useState<MemoryKind>("interest");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [settings, setSettings] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const refresh = useCallback(async () => {
    setLoading(true); setError(null);
    try { const data = await api.companionState(id); if (data.profile) setProfile(data.profile); setMemory(data.memory); setVoice(data.voice); }
    catch (e) { setError(String(e)); }
    finally { setLoading(false); }
  }, [id]);
  useEffect(() => { void refresh(); }, [refresh]);

  const run = async (action: () => Promise<unknown>, success?: string) => {
    setBusy(true); setError(null); setNotice(null);
    try { const result = await action(); if (Array.isArray(result)) setMemory((m) => ({ ...m, items: result as MemoryItem[] })); else if (result && typeof result === "object" && "settings" in result) setMemory(result as MemoryState); if (success) setNotice(success); return true; }
    catch (e) { setError(String(e)); return false; }
    finally { setBusy(false); }
  };
  const saveProfile = () => void run(() => api.saveCompanionProfile(id, profile), "Profil enregistré sur cet appareil.");
  const toggleMemory = (enabled: boolean) => void run(() => api.setCompanionMemory(id, enabled), enabled ? "Mémoire activée." : "Mémoire désactivée.");
  const addMemory = (event: FormEvent) => { event.preventDefault(); const value = draft.trim(); if (!value) return; void run(() => api.addCompanionMemory(id, kind, value), "Souvenir ajouté.").then((ok) => { if (ok) setDraft(""); }); };
  const updateMemory = (item: MemoryItem, text: string) => void run(() => api.updateCompanionMemory(id, item.id, text), "Souvenir modifié.");
  const deleteMemory = (item: MemoryItem) => void run(() => api.deleteCompanionMemory(id, item.id), "Souvenir supprimé.");
  const saveVoice = (next: VoiceSettings) => run(async () => { const data = await api.saveCompanionVoice(id, next); setVoice(data.voice); return data; }, "Voix enregistrée sur cet appareil.");
  const clearMemory = () => { if (window.confirm("Supprimer tous les souvenirs de ce compagnon ?")) void run(() => api.clearCompanionMemory(id), "Tous les souvenirs ont été supprimés."); };

  return <main className="companion">
    <header className="companion-head"><div><button onClick={() => { window.location.href = window.location.pathname; }}>← AI Hub</button><span className="companion-mark">♡</span><div><h1>AI Companion</h1><p>Une présence virtuelle, transparente et à ton rythme</p></div></div><button onClick={() => setSettings(!settings)}>{settings ? "Conversation" : "Personnaliser"}</button></header>
    {error && <div role="alert" className="companion-error">Échec du stockage natif : {error} <button onClick={() => void refresh()}>Réessayer</button></div>}{notice && <div role="status" className="companion-notice">{notice}</div>}
    {settings ? <div className="companion-settings">
      <section><h2>Ton compagnon</h2><label>Prénom<input value={profile.name} maxLength={40} onChange={(e) => setProfile({ ...profile, name: e.target.value })}/></label>
      <label>Relation<select value={profile.relationship} onChange={(e) => setProfile({ ...profile, relationship: e.target.value as Relationship })}>{RELATIONSHIPS.map(([value, label]) => <option key={value} value={value}>{label}</option>)}</select></label>
      <label>Caractère<input value={profile.traits.join(", ")} onChange={(e) => setProfile({ ...profile, traits: e.target.value.split(",").map((x) => x.trim()).filter(Boolean).slice(0, 4) as CompanionProfile["traits"] })}/></label><p className="companion-note">Les relations affectueuse et romantique restent refusées par le moteur tant qu’une vérification adulte n’est pas disponible.</p><button disabled={busy || loading} onClick={saveProfile}>Enregistrer le profil</button></section>
      <section><h2>Mémoire privée</h2><label className="check"><input type="checkbox" checked={memory.settings.enabled} disabled={loading || busy} onChange={(e) => toggleMemory(e.target.checked)}/> Autoriser la mémoire</label><p className="companion-note">Les souvenirs sont conservés dans le stockage natif AI Hub, séparément pour ce compagnon. Désactivée, la mémoire n’est pas utilisable par le moteur.</p>
        {loading ? <p role="status">Chargement des souvenirs…</p> : <><form onSubmit={addMemory}><select aria-label="Catégorie du souvenir" value={kind} onChange={(e) => setKind(e.target.value as MemoryKind)}>{MEMORY_KINDS.map((k) => <option key={k} value={k}>{labels[k]}</option>)}</select><input aria-label="Nouveau souvenir" placeholder="Ajouter un souvenir" value={draft} onChange={(e) => setDraft(e.target.value)}/><button disabled={busy || !memory.settings.enabled}>Ajouter</button></form><ul className="memory-list">{memory.items.map((item) => <li key={item.id}><input aria-label={`Modifier : ${labels[item.kind]}`} defaultValue={item.text} onBlur={(e) => { if (e.target.value !== item.text) updateMemory(item, e.target.value); }}/><button className="delete-memory" disabled={busy} onClick={() => deleteMemory(item)}>Supprimer</button></li>)}</ul><button className="clear-data" disabled={busy || !memory.items.length} onClick={clearMemory}>Effacer tous les souvenirs</button></>}
      </section>
      <VoiceSettingsSection name={profile.name} saved={voice} busy={busy || loading} onSave={saveVoice} />
    </div> : <section className="companion-chat"><div className="companion-welcome"><div className="avatar">{profile.name.trim().slice(0, 1).toUpperCase() || "♡"}</div><h2>Bonjour, je suis {profile.name || "ton compagnon"}.</h2><p>Je suis une intelligence artificielle. Configure un fournisseur pour démarrer la discussion.</p></div><div className="provider-needed"><strong>Connexion IA non configurée</strong><span>La mémoire et le profil sont chargés depuis le stockage natif.</span><button onClick={() => setSettings(true)}>Personnaliser mon compagnon</button></div>{!loading && <VoiceConversation companionId={id} name={profile.name} settings={voice} onOpenSettings={() => setSettings(true)} />}</section>}
    <footer className="companion-footer">AI Companion est une IA. Elle encourage les liens avec les personnes de confiance.</footer>
  </main>;
}
