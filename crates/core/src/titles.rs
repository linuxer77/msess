//! Titles for sessions their agent never named.
//!
//! Three sources, cheapest first:
//! 1. the agent's own title (txcript `Meta::title`), cleaned of injected
//!    context blocks like `<userPreferences>…</userPreferences>`;
//! 2. Codex's `session_index.jsonl` (`thread_name` per session id);
//! 3. the session's first real prompt — needs a parse, so it's derived in the
//!    background and kept in a small on-disk cache keyed by change cursor.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use txcript::common::{Block, Role};
use txcript::{Common, Transcript};

const TITLE_CHARS: usize = 96;

/// Strip leading/trailing injected XML-ish context blocks and collapse
/// whitespace. `None` when nothing human remains.
#[must_use]
pub fn clean(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    // Drop whole `<tag …>…</tag>` blocks at the start (agents prepend
    // instructions, environment context, command wrappers).
    loop {
        // A stray closing tag (`</image>` after a pasted image) carries nothing.
        if let Some(rest) = s.strip_prefix("</")
            && let Some(end) = rest.find('>')
            && rest[..end].chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            s = rest[end + 1..].trim_start();
            continue;
        }
        let Some(rest) = s.strip_prefix('<') else { break };
        let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
        if name.is_empty() {
            break;
        }
        let close = format!("</{name}>");
        match s.find(&close) {
            Some(end) => s = s[end + close.len()..].trim_start(),
            None => return None, // unterminated wrapper: all injected context
        }
    }
    let collapsed: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    let mut out: String = collapsed.chars().take(TITLE_CHARS).collect();
    if collapsed.chars().count() > TITLE_CHARS {
        out.push('…');
    }
    Some(out)
}

/// The first prompt a person actually typed.
#[must_use]
pub fn first_prompt(t: &Transcript<Common>) -> Option<String> {
    t.body
        .iter()
        .filter(|m| m.role == Role::User)
        .filter(|m| !m.content.iter().any(|b| matches!(b, Block::ToolResult { .. })))
        .flat_map(|m| m.content.iter())
        .find_map(|b| match b {
            Block::Text { text } => clean(text),
            _ => None,
        })
}

/// `thread_name` by session id from Codex's index (latest entry wins).
#[must_use]
pub fn codex_thread_names() -> HashMap<String, String> {
    #[derive(Deserialize)]
    struct Entry {
        id: String,
        thread_name: Option<String>,
    }
    let home = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|h| h.join(".codex")));
    let Some(path) = home.map(|h| h.join("session_index.jsonl")) else { return HashMap::new() };
    let Ok(text) = std::fs::read_to_string(path) else { return HashMap::new() };
    text.lines()
        .filter_map(|l| serde_json::from_str::<Entry>(l).ok())
        .filter_map(|e| Some((e.id, clean(&e.thread_name?)?)))
        .collect()
}

/// Derived titles on disk: key → (change cursor, title). A cursor mismatch
/// means the session changed and its title is re-derived.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct TitleCache {
    version: u32,
    entries: HashMap<String, (String, String)>,
}

const CACHE_VERSION: u32 = 2;

/// Where msess keeps the user's own data (annotations): unlike the cache,
/// never safe to delete. `$XDG_DATA_HOME/msess` (`~/.local/share/msess`),
/// `~/Library/Application Support/msess`, or `%APPDATA%\msess`.
#[must_use]
pub fn data_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        return std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("msess"));
    }
    let home = std::env::home_dir()?;
    if cfg!(target_os = "macos") {
        return Some(home.join("Library/Application Support/msess"));
    }
    Some(
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map_or_else(|| home.join(".local/share"), PathBuf::from)
            .join("msess"),
    )
}

/// Per-user cache directory for msess (`$XDG_CACHE_HOME/msess`,
/// `~/Library/Caches/msess`, `%LOCALAPPDATA%\msess`).
#[must_use]
pub fn cache_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("msess"));
    }
    let home = std::env::home_dir()?;
    if cfg!(target_os = "macos") {
        return Some(home.join("Library/Caches/msess"));
    }
    Some(std::env::var_os("XDG_CACHE_HOME").map_or_else(|| home.join(".cache"), PathBuf::from).join("msess"))
}

#[must_use]
pub fn cache_path() -> Option<PathBuf> {
    cache_dir().map(|d| d.join("titles.json"))
}

impl TitleCache {
    #[must_use]
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .filter(|c| c.version == CACHE_VERSION)
            .unwrap_or_default()
    }

    /// # Errors
    /// When the file can't be written.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec(&Self { version: CACHE_VERSION, entries: self.entries.clone() })?)?;
        std::fs::rename(tmp, path)
    }

    #[must_use]
    pub fn get(&self, key: &str, cursor: &str) -> Option<&str> {
        self.entries.get(key).filter(|(c, _)| !cursor.is_empty() && c == cursor).map(|(_, t)| t.as_str())
    }

    pub fn insert(&mut self, key: String, cursor: String, title: String) {
        self.entries.insert(key, (cursor, title));
    }

    /// Forget sessions that no longer exist.
    pub fn retain_keys(&mut self, live: &std::collections::HashSet<&str>) {
        self.entries.retain(|k, _| live.contains(k.as_str()));
    }
}
