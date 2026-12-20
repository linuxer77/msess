//! Data shapes that cross to the UI. Mirrored by `app/src/lib/types.ts`:
//! change both together. All serialize camelCase.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInfo {
    /// Stable id: `claude_code`, `codex`, `opencode`, `antigravity`, … or
    /// `claude_code:<account>` for an extra Claude Code account.
    pub id: String,
    /// The agent kind (`claude_code` for every Claude account).
    pub harness: String,
    /// Account label for extra accounts (e.g. `claude2`), else none.
    pub account: Option<String>,
    pub name: String,
    /// Sessions can be moved into this agent.
    pub writable: bool,
    /// The agent's CLI is on PATH.
    pub installed: bool,
    pub session_count: usize,
    /// One of the four headline agents (always shown).
    pub primary: bool,
    /// Disk used by this agent's sessions (measured ones; see `SessionSummary::size`).
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    /// Absolute working directory.
    pub path: String,
    /// Last path component, for display.
    pub name: String,
    pub session_count: usize,
    /// Agent ids with sessions in this project.
    pub agents: Vec<String>,
    pub last_active: Option<DateTime<Utc>>,
    /// Disk used by this project's sessions.
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    /// Opaque, unique handle for every other call. Not the agent's id.
    pub key: String,
    /// Source id: the agent, or `claude_code:<account>`.
    pub agent: String,
    /// The agent kind (`claude_code` for every Claude account).
    pub harness: String,
    pub account: Option<String>,
    /// The agent's own session id.
    pub id: String,
    pub title: Option<String>,
    pub cwd: Option<String>,
    /// Last component of `cwd`.
    pub project: Option<String>,
    pub git_branch: Option<String>,
    pub model: Option<String>,
    pub started_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
    /// Where it lives on disk (path or database id), for display.
    pub location: String,
    /// When this session was itself moved/forked from another.
    pub parent_id: Option<String>,
    /// Bytes on disk: the session file plus what belongs to it (Claude
    /// Code's subagent/tool-result folder, Antigravity's WAL and brain
    /// folder). For OpenCode, the session's rows in its shared database.
    /// `None` until measured.
    pub size: Option<u64>,
    /// The agent's own title when the user renamed the session in msess
    /// (`title` is then the user's).
    pub original_title: Option<String>,
    // ── the user's own annotations, stored only by msess ──
    pub pinned: bool,
    pub tags: Vec<String>,
    pub note: Option<String>,
}

/// Every tag in use, with how many sessions carry it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagInfo {
    pub name: String,
    pub count: usize,
}

/// A change to a session's annotations. Absent fields are left as they are;
/// `title: Some(None)`/`note: Some(None)` (JSON `null`) clears.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AnnotationPatch {
    pub pinned: Option<bool>,
    pub tags: Option<Vec<String>>,
    #[serde(deserialize_with = "double_option")]
    pub note: Option<Option<String>>,
    #[serde(deserialize_with = "double_option")]
    pub title: Option<Option<String>>,
}

/// `Some(None)` for an explicit JSON `null`, `None` for an absent field.
fn double_option<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// List order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortKey {
    /// Last activity, newest first (default).
    #[default]
    Recent,
    /// Last activity, oldest first.
    Oldest,
    /// Start time, newest first.
    Started,
    /// Size on disk, largest first (unmeasured last).
    Size,
    /// Title A–Z.
    Title,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteRequest {
    pub keys: Vec<String>,
    /// Remove for good instead of moving to the system trash.
    #[serde(default)]
    pub permanent: bool,
    /// Also delete sessions written to in the last few minutes (possibly
    /// still open in their agent). Skipped otherwise.
    #[serde(default)]
    pub force: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteResult {
    /// Sessions removed (or, for OpenCode without `permanent`, archived).
    pub deleted: Vec<String>,
    /// Bytes freed on disk (an OpenCode archive frees none).
    pub freed: u64,
    /// Sessions left alone, with the reason.
    pub skipped: Vec<Skipped>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    pub key: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SessionQuery {
    pub agent: Option<String>,
    /// Exact cwd to filter by.
    pub project: Option<String>,
    /// Case-insensitive match over title, project, id, branch, and model.
    pub text: Option<String>,
    /// Only sessions carrying this tag.
    #[serde(default)]
    pub tag: Option<String>,
    /// Only pinned sessions.
    #[serde(default)]
    pub pinned: bool,
    /// Order. Pinned sessions come first in `Recent` order.
    #[serde(default)]
    pub sort: SortKey,
    pub offset: usize,
    /// 0 means the default page size.
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenTotals {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDetail {
    pub summary: SessionSummary,
    pub message_count: usize,
    /// User messages that carry typed text (not tool results).
    pub prompt_count: usize,
    pub tool_call_count: usize,
    pub tokens: TokenTotals,
    pub models: Vec<String>,
    pub first_at: Option<DateTime<Utc>>,
    pub last_at: Option<DateTime<Utc>>,
    /// Files the agent read or changed, most recent first (capped).
    pub files_touched: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageItem {
    /// Position in the transcript; use for ranges and `blockFull`.
    pub index: usize,
    /// `user` or `assistant`. Tool results arrive on `user` messages.
    pub role: &'static str,
    pub timestamp: DateTime<Utc>,
    pub model: Option<String>,
    pub blocks: Vec<BlockView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditView {
    pub old: String,
    pub new: String,
}

/// One content block, display-ready. Long text is cut to keep IPC and DOM
/// small; `truncated` means `blockFull` returns more.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BlockView {
    Text {
        text: String,
        truncated: bool,
    },
    Thinking {
        text: String,
        truncated: bool,
        /// Provider-encrypted reasoning with no readable text.
        redacted: bool,
    },
    ToolCall {
        id: String,
        /// Canonical tool name (`Read`, `Edit`, `Bash`, `/command`, `mcp__…`).
        name: String,
        /// One line: the file, the command, the description.
        summary: String,
        /// The input, rendered for reading (command, content, or JSON).
        detail: String,
        truncated: bool,
        /// For Edit/MultiEdit: the replacements, for a diff view.
        edits: Vec<EditView>,
    },
    ToolResult {
        tool_use_id: String,
        text: String,
        is_error: bool,
        truncated: bool,
    },
    Image {
        media_type: String,
    },
    Artifact {
        name: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransferMode {
    /// Keep the original.
    Copy,
    /// Remove the original after a successful write (OpenCode archives).
    Move,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferRequest {
    pub key: String,
    /// Target agent id.
    pub target: String,
    pub mode: TransferMode,
    /// Half-open message range `[start, end)` to carry; whole session if absent.
    pub range: Option<(usize, usize)>,
    /// Carry everything verbatim. By default a copy is fitted for continuing:
    /// it starts at the source's last compaction summary (what the agent was
    /// actually working from), and old tool output and images are shortened.
    #[serde(default)]
    pub full_history: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferResult {
    pub target: String,
    /// The new session's id in the target agent.
    pub id: String,
    /// The new session's key in the refreshed library, when found.
    pub key: Option<String>,
    pub location: String,
    /// argv that resumes it, e.g. `["codex", "resume", "<id>"]`.
    pub resume_command: Vec<String>,
    pub cwd: Option<String>,
    pub source_removed: bool,
    pub messages_carried: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentHit {
    pub key: String,
    pub agent: String,
    pub title: Option<String>,
    pub project: Option<String>,
    pub score: u32,
    /// Matching lines with character ranges to highlight.
    pub lines: Vec<HitLine>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HitLine {
    /// Message index the line came from; absent for header matches.
    pub message: Option<usize>,
    pub text: String,
    pub highlights: Vec<(u32, u32)>,
}
