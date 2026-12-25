import type { CompanionSummary, ProviderView } from "../api-types";
import type { Chat } from "../hooks/useChat";
import { hostOf } from "../labels";
import { Composer } from "./Composer";
import { MessageList } from "./MessageList";

interface Props {
  companion: CompanionSummary;
  provider: ProviderView | null;
  chat: Chat;
  onOpenProvider: () => void;
  onGrantConsent: (providerId: string) => Promise<void>;
}

export function ChatView({ companion, provider, chat, onOpenProvider, onGrantConsent }: Props) {
  const ready = !!provider && provider.consent_valid && !!companion.name;
  const noProfile = !companion.name;

  return (
    <section className="cp-chat" aria-label="Discussion">
      {chat.problem && (
        <p className="cp-banner bad" role="alert">
          {chat.problem}
        </p>
      )}
      <MessageList chat={chat} companionId={companion.id} name={companion.name} canRetry={ready} />
      {ready ? (
        <Composer
          disabled={false}
          waiting={!!chat.waiting}
          onSend={chat.send}
          onCancel={() => void chat.cancel()}
          placeholder={`Écrire à ${companion.name}…`}
        />
      ) : (
        <div className="cp-gate">
          {noProfile ? (
            <>
              <h3>Donnez-lui un nom</h3>
              <p>Ce compagnon n'a pas encore de profil. Choisissez son nom et sa personnalité dans l'onglet Profil.</p>
            </>
          ) : !provider ? (
            <>
              <h3>Connectez une IA</h3>
              <p>
                {companion.name} a besoin d'un fournisseur pour répondre : OpenAI, ou un modèle qui tourne sur cet ordinateur avec Ollama.
              </p>
              <button type="button" className="primary" onClick={onOpenProvider}>
                Choisir un fournisseur
              </button>
            </>
          ) : (
            <>
              <h3>Autoriser l'envoi vers {hostOf(provider.base_url)}</h3>
              <p>
                Pour répondre, {companion.name} envoie à ce fournisseur vos derniers messages, son profil et, si la mémoire est activée,
                les souvenirs autorisés. Rien n'est envoyé avant votre accord, et vous pouvez le retirer à tout moment.
              </p>
              <button type="button" className="primary" onClick={() => void onGrantConsent(provider.id)}>
                J'autorise l'envoi vers {hostOf(provider.base_url)}
              </button>
            </>
          )}
        </div>
      )}
    </section>
  );
}
