import { invoke } from "@tauri-apps/api/core";
import type {
  CompanionData,
  CompanionOverview,
  ConnectionTest,
  ConversationSummary,
  DeletionPreview,
  DeletionReport,
  ProviderInput,
  ProviderView,
  SendResult,
} from "./api-types";
import type {
  CompanionProfile,
  InputMode,
  MemoryItem,
  MemoryKind,
  MemoryState,
  SpeechOrigin,
  Speakable,
  VoiceBlock,
  VoiceCapabilities,
  VoiceChoice,
  VoiceSettings,
  VoiceState,
  VoiceStep,
} from "./contract";
import type { Conversation } from "./conversation";

/**
 * Every Companion command. Errors reject with a short code string (`not_found`, `busy`, `no_consent`,
 * `invalid: profile:requires_adult`…) that `errors.ts` turns into text; nothing here sends a request to a
 * provider: the network lives in Rust.
 */
export const companionApi = {
  // companions
  list: () => invoke<CompanionOverview>("list_companions"),
  create: (profile: CompanionProfile | null) => invoke<string>("create_companion", { profile }),
  setActive: (companionId: string) => invoke<void>("set_active_companion", { companionId }),
  state: (companionId: string) => invoke<CompanionData>("get_companion_state", { companionId }),
  saveProfile: (companionId: string, profile: CompanionProfile) =>
    invoke<CompanionData>("save_companion_profile", { companionId, profile }),
  saveVoice: (companionId: string, voice: VoiceSettings) =>
    invoke<CompanionData>("save_companion_voice", { companionId, voice }),
  // memory
  setMemoryEnabled: (companionId: string, enabled: boolean) =>
    invoke<MemoryState>("set_companion_memory_enabled", { companionId, enabled }),
  setMemoryKindAllowed: (companionId: string, kind: MemoryKind, allowed: boolean) =>
    invoke<MemoryState>("set_companion_memory_kind_allowed", { companionId, kind, allowed }),
  addMemory: (companionId: string, kind: MemoryKind, text: string) =>
    invoke<MemoryItem[]>("add_companion_memory", { companionId, kind, text }),
  updateMemory: (companionId: string, memoryId: string, text: string) =>
    invoke<MemoryItem[]>("update_companion_memory", { companionId, memoryId, text }),
  deleteMemory: (companionId: string, memoryId: string) =>
    invoke<MemoryItem[]>("delete_companion_memory", { companionId, memoryId }),
  clearMemory: (companionId: string) => invoke<MemoryItem[]>("clear_companion_memory", { companionId }),
  // providers and keys
  providers: () => invoke<ProviderView[]>("list_providers"),
  saveProvider: (input: ProviderInput) => invoke<ProviderView>("save_provider", { input }),
  deleteProvider: (providerId: string) => invoke<string[]>("delete_provider", { providerId }),
  setProviderKey: (providerId: string, key: string) => invoke<void>("set_provider_key", { providerId, key }),
  clearProviderKey: (providerId: string) => invoke<void>("clear_provider_key", { providerId }),
  bindProvider: (companionId: string, providerId: string | null) =>
    invoke<void>("bind_companion_provider", { companionId, providerId }),
  grantConsent: (providerId: string) => invoke<ProviderView>("grant_provider_consent", { providerId }),
  revokeConsent: (providerId: string) => invoke<ProviderView>("revoke_provider_consent", { providerId }),
  testProvider: (providerId: string) => invoke<ConnectionTest>("test_provider_connection", { providerId }),
  // conversations and sending
  conversations: (companionId: string) => invoke<ConversationSummary[]>("list_conversations", { companionId }),
  conversation: (companionId: string, conversationId: string) =>
    invoke<Conversation>("get_conversation", { companionId, conversationId }),
  createConversation: (companionId: string) => invoke<Conversation>("create_conversation", { companionId }),
  deleteConversation: (companionId: string, conversationId: string) =>
    invoke<void>("delete_conversation", { companionId, conversationId }),
  clearHistory: (companionId: string) => invoke<number>("clear_conversation_history", { companionId }),
  send: (requestId: string, companionId: string, conversationId: string | null, text: string) =>
    invoke<SendResult>("send_companion_message", { requestId, companionId, conversationId, text }),
  retry: (requestId: string, companionId: string, conversationId: string, messageId: string) =>
    invoke<SendResult>("retry_companion_message", { requestId, companionId, conversationId, messageId }),
  cancel: (requestId: string) => invoke<string>("cancel_companion_reply", { requestId }),
  voiceReadiness: (settings: VoiceSettings, capabilities: VoiceCapabilities, language: string, callActive: boolean) =>
    invoke<VoiceBlock | null>("companion_voice_readiness", { settings, capabilities, language, callActive }),
  chooseVoice: (settings: VoiceSettings, capabilities: VoiceCapabilities, language: string) =>
    invoke<VoiceChoice | null>("companion_choose_voice", { settings, capabilities, language }),
  mayReadAloud: (settings: VoiceSettings, capabilities: VoiceCapabilities, language: string, origin: SpeechOrigin) =>
    invoke<boolean>("companion_may_read_aloud", { settings, capabilities, language, origin }),
  voiceStep: (state: VoiceState, event: string, mode: InputMode, mayStart: boolean) =>
    invoke<VoiceStep | null>("companion_voice_step", { state, event, mode, mayStart }),
  speakable: (text: string) => invoke<Speakable>("companion_speakable", { text }),
  companionReply: (companionId: string, transcript: string, voice: boolean) =>
    invoke<string>("companion_reply", { companionId, transcript, voice }),
  // deletion
  previewDeletion: (companionId: string) => invoke<DeletionPreview>("preview_companion_deletion", { companionId }),
  deleteCompanion: (companionId: string, confirmName: string) =>
    invoke<DeletionReport>("delete_companion", { companionId, confirmName }),
  deleteAll: (confirm: string) => invoke<DeletionReport>("delete_all_companion_data", { confirm }),
};
