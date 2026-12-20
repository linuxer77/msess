// Mirrors crates/core/src/model.rs. Change both together.
// Dates are ISO-8601 strings (UTC).

/** Stable agent ids. Others may appear (cursor, grok, pi, …). */
export type AgentId = "claude_code" | "codex" | "opencode" | "antigravity" | (string & {});

export interface AgentInfo {
  /** Source id: the agent, or `claude_code:<account>` for an extra Claude account. */
  id: AgentId;
  /** Agent kind — `claude_code` for every Claude account. */
  harness: string;
  /** Account label for extra accounts (e.g. "claude2"), else null. */
  account: string | null;
  /** e.g. "Claude Code · claude2". */
  name: string;
  /** Sessions can be moved into this agent. */
  writable: boolean;
  /** The agent's CLI is on PATH. */
  installed: boolean;
  sessionCount: number;
  /** One of the four headline agents (always shown). */
  primary: boolean;
  /** Bytes on disk used by this agent's sessions (measured ones). */
  bytes: number;
}

export interface ProjectInfo {
  path: string;
  name: string;
  sessionCount: number;
  agents: AgentId[];
  lastActive: string | null;
  /** Bytes on disk used by this project's sessions. */
  bytes: number;
}

export interface SessionSummary {
  /** Opaque handle for every other call. Not the agent's own id. */
  key: string;
  /** Source id (see AgentInfo.id). */
  agent: AgentId;
  harness: string;
  account: string | null;
  /** The agent's own session id. */
  id: string;
  title: string | null;
  cwd: string | null;
  /** Last path component of cwd. */
  project: string | null;
  gitBranch: string | null;
  model: string | null;
  startedAt: string;
  updatedAt: string | null;
  location: string;
  parentId: string | null;
  /**
   * Bytes on disk: the session file plus what belongs to it (Claude Code's
   * subagent folder, Antigravity's brain folder). OpenCode: its rows in the
   * shared database. null until measured (OpenCode is measured in the
   * background after launch; a `library://changed` event follows).
   */
  size: number | null;
  /** The agent's own title when the user renamed it in msess (`title` is then the user's). */
  originalTitle: string | null;
  // The user's own annotations, stored only by msess, never in agent files.
  pinned: boolean;
  /** Lowercase, no spaces, no leading '#'. */
  tags: string[];
  note: string | null;
}

/** Every tag in use, with how many sessions carry it (most used first). */
export interface TagInfo {
  name: string;
  count: number;
}

/**
 * A change to a session's annotations. Omit a field to leave it; send null
 * for `note`/`title` to clear (title null = back to the agent's title).
 * `tags` replaces the whole list ([] clears).
 */
export interface AnnotationPatch {
  pinned?: boolean;
  tags?: string[];
  note?: string | null;
  title?: string | null;
}

/**
 * List order. "recent" = last activity newest first (pinned sessions lead);
 * "oldest" = last activity oldest first; "started" = start time newest first;
 * "size" = largest first; "title" = A–Z.
 */
export type SortKey = "recent" | "oldest" | "started" | "size" | "title";

export interface DeleteRequest {
  keys: string[];
  /** Remove for good instead of the system trash. */
  permanent?: boolean;
  /** Also delete sessions written to in the last 2 minutes (may still be open). */
  force?: boolean;
}

export interface DeleteResult {
  /** Keys removed. OpenCode sessions without `permanent` are archived (OpenCode's own reversible removal; frees nothing). */
  deleted: string[];
  /** Bytes freed. */
  freed: number;
  /** Left alone, with a human-readable reason (e.g. recently active). */
  skipped: { key: string; reason: string }[];
}

export interface SessionQuery {
  agent?: AgentId | null;
  /** Exact cwd. */
  project?: string | null;
  /** Matches title, project, id, branch, model, tags, note. */
  text?: string | null;
  /** Only sessions carrying this tag. */
  tag?: string | null;
  /** Only pinned sessions. */
  pinned?: boolean;
  /** Default "recent". */
  sort?: SortKey;
  offset?: number;
  /** 0 or omitted = 100. Max 500. */
  limit?: number;
}

export interface Page<T> {
  items: T[];
  total: number;
  offset: number;
}

export interface TokenTotals {
  input: number;
  output: number;
  cacheRead: number;
}

export interface SessionDetail {
  summary: SessionSummary;
  messageCount: number;
  promptCount: number;
  toolCallCount: number;
  tokens: TokenTotals;
  models: string[];
  firstAt: string | null;
  lastAt: string | null;
  /** Most recent first. */
  filesTouched: string[];
}

export interface EditView {
  old: string;
  new: string;
}

/** Long text is cut; `truncated` means blockFull() returns more. */
export type BlockView =
  | { kind: "text"; text: string; truncated: boolean }
  | { kind: "thinking"; text: string; truncated: boolean; redacted: boolean }
  | {
      kind: "toolCall";
      id: string;
      /** Read, Write, Edit, Bash, /command, mcp__x__y, or an agent-specific name. */
      name: string;
      /** One line: file, command, or description. */
      summary: string;
      detail: string;
      truncated: boolean;
      edits: EditView[];
    }
  | { kind: "toolResult"; toolUseId: string; text: string; isError: boolean; truncated: boolean }
  | { kind: "image"; mediaType: string }
  | { kind: "artifact"; name: string };

export interface MessageItem {
  /** Position in the transcript. Use for ranges and blockFull(). */
  index: number;
  /** Tool results arrive on "user" messages. */
  role: "user" | "assistant";
  timestamp: string;
  model: string | null;
  blocks: BlockView[];
}

export type TransferMode = "copy" | "move";

export interface TransferRequest {
  key: string;
  target: AgentId;
  mode: TransferMode;
  /** Half-open [start, end) message range; whole session when omitted. */
  range?: [number, number] | null;
  /** How much history to carry. Balanced preset when omitted. */
  fit?: FitOptions;
}

/**
 * How much history a moved session carries. The target re-reads all of it
 * on its first request with nothing cached, so this sets what that costs.
 * `null` in a count means "all".
 */
export interface FitOptions {
  /** Start at the source's last compaction summary (Claude Code). */
  fromCompaction: boolean;
  /** Tool calls become one-line notes ("[Bash: cargo build] → error …"); no outputs. */
  toolNotes: boolean;
  /** Tool results, counted from the end, kept in full (up to recentChars). */
  recentResults: number | null;
  /** Cap per recent result, characters. */
  recentChars: number | null;
  /** Characters kept of each older result (0 = just a "trimmed" marker). */
  olderChars: number | null;
  /** Images, counted from the end, kept. */
  images: number | null;
}

/** Presets, exactly as the backend defines them. */
export const FIT_PRESETS: Record<'lean' | 'balanced' | 'full', FitOptions> = {
  lean: { fromCompaction: true, toolNotes: true, recentResults: 0, recentChars: 24000, olderChars: 600, images: 0 },
  balanced: { fromCompaction: true, toolNotes: false, recentResults: 12, recentChars: 24000, olderChars: 600, images: 2 },
  full: { fromCompaction: false, toolNotes: false, recentResults: null, recentChars: null, olderChars: null, images: null },
};

/** What a move would carry, before it's written (estimate_transfer). */
/** The model a target agent continues with, when msess can tell (OpenCode). */
export interface TargetModel { provider: string; model: string; free: boolean }

export interface TransferEstimate {
  /** Approximate tokens the target reads on its first request. */
  tokens: number;
  /** Same estimate for the whole session carried verbatim. */
  sourceTokens: number;
  messages: number;
  toolCalls: number;
  images: number;
}

export interface TransferResult {
  target: AgentId;
  id: string;
  /** Key of the new session after the library refresh, if found. */
  key: string | null;
  location: string;
  resumeCommand: string[];
  cwd: string | null;
  sourceRemoved: boolean;
  messagesCarried: number;
}

export interface HitLine {
  message: number | null;
  text: string;
  /** [start, end) character ranges into text. */
  highlights: [number, number][];
}

export interface ContentHit {
  key: string;
  agent: AgentId;
  title: string | null;
  project: string | null;
  score: number;
  lines: HitLine[];
}

export interface Settings {
  /** Terminal to open agents in. Empty = auto-detect. */
  terminal: string;
  defaultMode: TransferMode;
}

export interface LibraryStatus {
  sessions: number;
  scannedAt: string;
}
