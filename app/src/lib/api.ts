// The only module that talks to the Rust backend. UI code imports from here.
//
// Outside Tauri (plain `npm run dev` in a browser) every call is served by
// ./mock.ts, so the UI can be designed and previewed without the backend.

import type {
  AgentId,
  AgentInfo,
  AnnotationPatch,
  ContentHit,
  FitOptions,
  TargetModel,
  TransferEstimate,
  DeleteRequest,
  DeleteResult,
  TagInfo,
  LibraryStatus,
  MessageItem,
  Page,
  ProjectInfo,
  SessionDetail,
  SessionQuery,
  SessionSummary,
  Settings,
  TransferRequest,
  TransferResult,
} from "./types";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

type Args = Record<string, unknown>;

async function call<T>(cmd: string, args?: Args): Promise<T> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  const { mockCall } = await import("./mock");
  return mockCall<T>(cmd, args ?? {});
}

/** Backend errors arrive as strings; normalize for display. */
export function errorMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}

export const api = {
  /** Resolves once the first scan has finished; cheap afterwards. */
  status: () => call<LibraryStatus>("status"),
  /** Re-scan every agent's storage. */
  rescan: () => call<LibraryStatus>("rescan"),

  agents: () => call<AgentInfo[]>("agents"),
  projects: () => call<ProjectInfo[]>("projects"),
  listSessions: (query: SessionQuery) => call<Page<SessionSummary>>("list_sessions", { query }),

  /** Parses the transcript (cached for the 3 most recent). */
  sessionDetail: (key: string) => call<SessionDetail>("session_detail", { key }),
  sessionMessages: (key: string, offset: number, limit: number) =>
    call<Page<MessageItem>>("session_messages", { key, offset, limit }),
  /** Untruncated text of one block (for "show more"). */
  blockFull: (key: string, message: number, block: number) =>
    call<string>("block_full", { key, message, block }),

  /** What moving `key` (optionally a message range) with `fit` would carry. Parses the session (~0.1–1 s for long ones, cached after): debounce. */
  estimateTransfer: (key: string, range: [number, number] | null, fit: FitOptions) =>
    call<TransferEstimate>("estimate_transfer", { key, range, fit }),
  /** The model `target` continues with, when known (OpenCode), to warn about free tiers. */
  targetModel: (target: string) => call<TargetModel | null>("target_model", { target }),
  /** Pin, tag, note, or rename a session (msess's own data). Returns the updated row. */
  annotate: (key: string, patch: AnnotationPatch) => call<SessionSummary>("annotate", { key, patch }),
  /** Tags in use, most used first. */
  tags: () => call<TagInfo[]>("tags"),
  /** Delete sessions: system trash by default; recently active ones are skipped unless `force`. */
  deleteSessions: (request: DeleteRequest) => call<DeleteResult>("delete_sessions", { request }),

  /** Exact-phrase search across contents (case-insensitive unless the pattern has capitals). Cached on disk: ~0.3 s. */
  searchContent: (pattern: string, limit = 30) => call<ContentHit[]>("search_content", { pattern, limit }),

  transfer: (request: TransferRequest) => call<TransferResult>("transfer", { request }),
  /** Open a session in its own agent, in a new terminal window. Returns the terminal used. */
  openSession: (key: string) => call<string>("open_session", { key }),
  /** Open a just-transferred session by agent + id (when its key wasn't found). */
  openAgentSession: (agent: AgentId, id: string, cwd: string | null) =>
    call<string>("open_agent_session", { agent, id, cwd }),

  getSettings: () => call<Settings>("get_settings"),
  setSettings: (settings: Settings) => call<Settings>("set_settings", { settings }),
};

/**
 * Sessions appeared, vanished, or changed on disk (background refresh after
 * launch or when the window regains focus). Returns an unsubscribe function.
 */
export async function onLibraryChanged(cb: () => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen("library://changed", () => cb());
}

/**
 * Background-derived titles changed (untitled sessions get their first prompt).
 * Fires repeatedly while the job runs. Returns an unsubscribe function.
 */
export async function onTitlesUpdated(cb: () => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen("library://titles", () => cb());
}
