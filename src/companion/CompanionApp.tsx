import { useEffect, useState } from "react";
import { companionApi } from "./api";
import type { CompanionOverview, CompanionSummary, DeletionReport, ProviderView } from "./api-types";
import { Avatar } from "./components/Avatar";
import { ChatView } from "./components/ChatView";
import { CreateCompanion } from "./components/CreateCompanion";
import { DataView } from "./components/DataView";
import { Dialog } from "./components/Dialog";
import { MemoryView } from "./components/MemoryView";
import { ProfileView } from "./components/ProfileView";
import { ProviderSettings } from "./components/ProviderSettings";
import { Rail } from "./components/Rail";
import { ReportDialog } from "./components/ReportDialog";
import { VoiceConversation } from "../components/VoiceConversation";
import { VoiceSettingsSection } from "../components/VoiceSettings";
import { DEFAULT_VOICE_SETTINGS, type VoiceSettings } from "./contract";
import { explain, explainWarning } from "./errors";
import { useChat } from "./hooks/useChat";
import { useCompanions } from "./hooks/useCompanions";
import { RELATIONSHIP_LABEL, displayName } from "./labels";

type Tab = "chat" | "profile" | "memory" | "provider" | "voice" | "voice-chat" | "data";
const TABS: Array<{ id: Tab; label: string }> = [
  { id: "chat", label: "Discussion" },
  { id: "profile", label: "Profil" },
  { id: "memory", label: "Mémoire" },
  { id: "provider", label: "Fournisseur IA" },
  { id: "voice", label: "Voix" },
  { id: "voice-chat", label: "Conversation vocale" },
  { id: "data", label: "Données" },
];

export function CompanionApp() {
  const { overview, providers, active, error, refresh, create, activate } = useCompanions();
  const [creating, setCreating] = useState(false);
  const [report, setReport] = useState<DeletionReport | null>(null);
  const [noticesHidden, setNoticesHidden] = useState(false);

  if (!overview || !active) {
    if (error) {
      return (
        <main className="cp-boot" role="alert">
          <h1>AI Companion</h1>
          <p>{error}</p>
          <button type="button" onClick={() => void refresh()}>
            Réessayer
          </button>
        </main>
      );
    }
    if (!overview) return <main className="cp-boot">Chargement…</main>;
  }

  const afterDeletion = async (r: DeletionReport) => {
    setReport(r);
    await refresh();
  };

  if (overview.companions.length === 0 || !active) {
    return (
      <main className="cp-welcome">
        <div className="cp-welcome-card">
          <h1>Faites la connaissance de votre compagnon</h1>
          <p>
            Un compagnon est une présence qui vous écoute, se souvient de ce que vous choisissez de lui confier, et vous répond grâce à l'IA de votre choix. Vos conversations et vos souvenirs
            restent sur cet ordinateur.
          </p>
          <CreateCompanion overview={overview} onCreate={async (profile) => void (await create(profile))} />
        </div>
        {report && <ReportDialog report={report} onClose={() => setReport(null)} />}
      </main>
    );
  }

  return (
    <>
      {overview.notices.length > 0 && !noticesHidden && (
        <div className="cp-notices" role="status">
          {overview.notices.map((code) => (
            <p key={code}>{explainWarning(code)}</p>
          ))}
          <button type="button" onClick={() => setNoticesHidden(true)}>
            Masquer
          </button>
        </div>
      )}
      <Workspace key={active.id} companion={active} overview={overview} providers={providers} refresh={refresh} onActivate={(id) => void activate(id)} onNew={() => setCreating(true)} onDeleted={(r) => void afterDeletion(r)} />
      {creating && (
        <Dialog title="Nouveau compagnon" onClose={() => setCreating(false)}>
          <CreateCompanion
            overview={overview}
            onCancel={() => setCreating(false)}
            onCreate={async (profile) => {
              await create(profile);
              setCreating(false);
            }}
          />
        </Dialog>
      )}
      {report && <ReportDialog report={report} onClose={() => setReport(null)} />}
    </>
  );
}

interface WorkspaceProps {
  companion: CompanionSummary;
  overview: CompanionOverview;
  providers: ProviderView[];
  refresh: () => Promise<void>;
  onActivate: (id: string) => void;
  onNew: () => void;
  onDeleted: (report: DeletionReport) => void;
}

function Workspace({ companion, overview, providers, refresh, onActivate, onNew, onDeleted }: WorkspaceProps) {
  const chat = useChat(companion.id);
  const [tab, setTab] = useState<Tab>("chat");
  const [voice, setVoice] = useState<VoiceSettings>(DEFAULT_VOICE_SETTINGS);
  const [voiceReady, setVoiceReady] = useState(false);
  const [voiceBusy, setVoiceBusy] = useState(false);
  const [voiceError, setVoiceError] = useState<string | null>(null);
  const [voiceSaved, setVoiceSaved] = useState(false);
  const provider = providers.find((p) => p.id === companion.provider_id) ?? null;

  useEffect(() => {
    let alive = true;
    companionApi.state(companion.id)
      .then((data) => {
        if (!alive) return;
        setVoice(data.voice ?? DEFAULT_VOICE_SETTINGS);
        setVoiceReady(true);
      })
      .catch((error) => {
        if (!alive) return;
        setVoiceError(explain(error));
        setVoiceReady(true);
      });
    return () => { alive = false; };
  }, [companion.id]);

  const saveVoice = async (next: VoiceSettings): Promise<boolean> => {
    setVoiceBusy(true);
    setVoiceError(null);
    setVoiceSaved(false);
    try {
      const saved = await companionApi.saveVoice(companion.id, next);
      setVoice(saved.voice);
      setVoiceSaved(true);
      return true;
    } catch (error) {
      setVoiceError(explain(error));
      return false;
    } finally {
      setVoiceBusy(false);
    }
  };

  const grantConsent = async (providerId: string) => {
    try {
      await companionApi.grantConsent(providerId);
      await refresh();
    } catch (e) {
      chat.setProblem(explain(e));
    }
  };

  const status = chat.waiting ? "réfléchit…" : provider ? provider.label : "aucune IA connectée";

  return (
    <div className="cp-shell">
      <Rail overview={overview} active={companion} chat={chat} onActivate={onActivate} onNew={onNew} />
      <main className="cp-main">
        <header className="cp-head">
          <Avatar id={companion.id} name={companion.name} size={52} />
          <div>
            <h2 className="cp-name">{displayName(companion.name)}</h2>
            <p className="cp-meta">
              {companion.relationship ? RELATIONSHIP_LABEL[companion.relationship] : "Sans profil"} · <span className={chat.waiting ? "cp-live" : ""}>{status}</span>
            </p>
          </div>
        </header>
        <div className="cp-tabs" role="tablist" aria-label="Sections">
          {TABS.map((t) => (
            <button key={t.id} type="button" role="tab" id={`cp-tab-${t.id}`} aria-selected={tab === t.id} aria-controls={`cp-pane-${t.id}`} className={tab === t.id ? "on" : ""} onClick={() => setTab(t.id)}>
              {t.label}
            </button>
          ))}
        </div>
        <div className="cp-pane" role="tabpanel" id={`cp-pane-${tab}`} aria-labelledby={`cp-tab-${tab}`}>
          {tab === "chat" && <ChatView companion={companion} provider={provider} chat={chat} voice={voice} onOpenProvider={() => setTab("provider")} onGrantConsent={grantConsent} />}
          {tab === "profile" && <ProfileView companion={companion} overview={overview} onSaved={refresh} />}
          {tab === "memory" && <MemoryView companionId={companion.id} name={companion.name} />}
          {tab === "provider" && <ProviderSettings companion={companion} providers={providers} overview={overview} onChanged={refresh} />}
          {tab === "voice" && (
            <section className="cp-voice-pane">
              {voiceError && <p className="cp-banner bad" role="alert">{voiceError}</p>}
              {voiceSaved && <p className="cp-banner ok" role="status">Voix enregistrée sur cet appareil.</p>}
              {voiceReady ? (
                <VoiceSettingsSection name={companion.name ?? ""} saved={voice} busy={voiceBusy} onSave={saveVoice} />
              ) : <p className="cp-muted">Chargement des réglages de voix…</p>}
            </section>
          )}
          {tab === "voice-chat" && (
            <section className="cp-voice-pane">
              {voiceError && <p className="cp-banner bad" role="alert">{voiceError}</p>}
              {voiceReady ? (
                <VoiceConversation
                  companionId={companion.id}
                  name={companion.name ?? ""}
                  settings={voice}
                  onOpenSettings={() => setTab("voice")}
                />
              ) : <p className="cp-muted">Chargement des réglages de voix…</p>}
            </section>
          )}
          {tab === "data" && (
            <DataView
              companion={companion}
              onHistoryCleared={() => {
                chat.startNew();
                void chat.refreshSummaries();
              }}
              onDeleted={onDeleted}
            />
          )}
        </div>
      </main>
    </div>
  );
}
