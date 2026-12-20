//! The saved session list: what the last scan found, so the next launch shows
//! it at once and only re-reads sessions whose files changed since.
//!
//! Each entry keeps a change cursor (`local::file_cursor`: mtime and size,
//! plus a SQLite `-wal` beside the file). A refresh lists every store's files
//! without reading them, compares cursors, and parses only what's new or
//! changed. Database-backed stores (OpenCode) answer their listing in one
//! query and are re-listed whole.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use txcript::local::{self, Session, Snapshot};

use crate::agents::Source;
use crate::storage;
use crate::titles;

/// Bump when msess or the vendored session library changes how a session's metadata
/// is read, so an old index can't serve stale or differently-shaped data.
const SCHEMA: u32 = 4;

/// One session as discovery found it: which source it came from, its change
/// cursor (empty when unknown: always re-read), and whether this pass parsed
/// it (`fresh`) or reused the previous copy.
pub struct Found {
    pub session: Session,
    pub source: usize,
    pub cursor: String,
    pub fresh: bool,
    /// Bytes on disk, when measured (OpenCode sessions are measured later,
    /// in the background: see `Library::measure_sizes`).
    pub size: Option<u64>,
}

/// What the previous pass knew, per source id and file: the cursor it saw and
/// the session it built. Empty for a full scan.
/// What a pass saw for one file: its cursor, the session, and its size.
type Seen = (String, Snapshot, Option<u64>);

#[derive(Default)]
pub struct Known {
    files: HashMap<String, HashMap<PathBuf, Seen>>,
    /// Database-backed sessions (OpenCode) by id: cursor and measured size.
    rows: HashMap<String, HashMap<String, (String, Option<u64>)>>,
}

impl Known {
    pub(crate) fn insert(&mut self, source: &str, cursor: &str, session: &Session, size: Option<u64>) {
        if cursor.is_empty() {
            return;
        }
        match (session.file(), session.snapshot()) {
            (Some(file), Some(snap)) => {
                self.files
                    .entry(source.to_string())
                    .or_default()
                    .insert(file.to_path_buf(), (cursor.to_string(), snap, size));
            }
            _ => {
                self.rows
                    .entry(source.to_string())
                    .or_default()
                    .insert(session.meta.id.clone(), (cursor.to_string(), size));
            }
        }
    }

    fn file(&self, source: &str, path: Option<&Path>, cursor: &str) -> Option<&Seen> {
        path.and_then(|p| self.files.get(source)?.get(p)).filter(|(seen, ..)| !cursor.is_empty() && seen == cursor)
    }

    fn reuse(&self, source: &str, path: &Path, cursor: &str) -> Option<Session> {
        self.file(source, Some(path), cursor).and_then(|(_, snap, _)| Session::from_snapshot(snap.clone()))
    }

    fn row_size(&self, source: &str, id: &str, cursor: &str) -> Option<u64> {
        let (seen, size) = self.rows.get(source)?.get(id)?;
        (!cursor.is_empty() && seen == cursor).then_some(*size)?
    }
}

/// Every session from every source, reading only files whose cursor differs
/// from `known`. Safe to run without holding the library: it touches only the
/// agents' stores.
#[must_use]
pub fn discover(sources: &[Source], known: &Known) -> Vec<Found> {
    let mut out = Vec::new();
    for (i, src) in sources.iter().enumerate() {
        let root = src.projects_root();
        let reuse = |path: &Path, cursor: &str| known.reuse(&src.id, path, cursor);
        // Extra accounts always have a root; the default store uses its own.
        if let Some(found) = local::discover_incremental(src.harness, root.as_deref(), &reuse) {
            out.extend(found.into_iter().map(|(session, cursor)| {
                let seen = known.file(&src.id, session.file(), &cursor);
                let fresh = seen.is_none();
                // Unchanged: the size measured last time. Changed: measure now
                // (a stat per file, plus Claude's side folder).
                let size = match seen {
                    Some((_, _, Some(size))) => Some(*size),
                    _ => session.file().map(|f| storage::session_size(session.harness, f)),
                };
                Found { session, source: i, cursor, fresh, size }
            }));
        } else if root.is_none() {
            let sessions = local::discover_store(src.harness);
            let cursors = local::fingerprints(&sessions);
            out.extend(sessions.into_iter().zip(cursors).map(|(session, cursor)| {
                let size = match session.file() {
                    Some(f) => Some(storage::session_size(session.harness, f)),
                    None => known.row_size(&src.id, &session.meta.id, &cursor),
                };
                Found { session, source: i, cursor, fresh: true, size }
            }));
        }
    }
    // Titles for what was just read: strip injected context; Codex keeps its
    // thread names in a side index. Reused sessions were cleaned when read.
    let needs_codex = out
        .iter()
        .any(|f| f.session.harness == txcript::HarnessId::Codex && f.session.meta.title.is_none());
    let codex_names = if needs_codex { titles::codex_thread_names() } else { HashMap::new() };
    for f in &mut out {
        let meta = &mut f.session.meta;
        if f.fresh {
            meta.title = meta.title.as_deref().and_then(titles::clean);
        }
        // Some agents record the folder URL-encoded (`Programming%20Stuff`),
        // which splits one project in two and breaks opening a terminal there.
        if let Some(fixed) = meta.cwd.as_deref().and_then(decode_cwd) {
            meta.cwd = Some(fixed);
        }
        if meta.title.is_none() && f.session.harness == txcript::HarnessId::Codex {
            meta.title = codex_names.get(&meta.id).and_then(|t| titles::clean(t));
        }
    }
    out
}

/// `cwd` with `%XX` escapes decoded, when that names a real folder and the
/// raw string doesn't.
fn decode_cwd(cwd: &str) -> Option<String> {
    if !cwd.contains('%') || Path::new(cwd).is_dir() {
        return None;
    }
    let bytes = cwd.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = cwd.get(i + 1..i + 3)
            && let Ok(b) = u8::from_str_radix(hex, 16)
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let decoded = String::from_utf8(out).ok()?;
    Path::new(&decoded).is_dir().then_some(decoded)
}

#[derive(Serialize, Deserialize)]
struct Saved {
    schema: u32,
    msess: String,
    entries: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    source: String,
    cursor: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<u64>,
    session: Snapshot,
}

#[must_use]
pub fn path() -> Option<PathBuf> {
    titles::cache_dir().map(|d| d.join("sessions.json"))
}

/// The saved list, mapped onto today's sources. Entries from a source that no
/// longer exists are dropped. `None` when there is no usable index: missing,
/// unreadable, or written by another schema or msess version.
#[must_use]
pub fn load(sources: &[Source]) -> Option<Vec<Found>> {
    let bytes = std::fs::read(path()?).ok()?;
    let saved: Saved = serde_json::from_slice(&bytes).ok()?;
    if saved.schema != SCHEMA || saved.msess != env!("CARGO_PKG_VERSION") {
        return None;
    }
    let at: HashMap<&str, usize> = sources.iter().enumerate().map(|(i, s)| (s.id.as_str(), i)).collect();
    Some(
        saved
            .entries
            .into_iter()
            .filter_map(|e| {
                let source = *at.get(e.source.as_str())?;
                let session = Session::from_snapshot(e.session)?;
                Some(Found { session, source, cursor: e.cursor, fresh: false, size: e.size })
            })
            .collect(),
    )
}

/// Write the list atomically (temp file, then rename), so a crash mid-write
/// leaves the previous index rather than a torn one.
///
/// # Errors
/// When the cache directory can't be written.
pub fn save<'a>(
    entries: impl Iterator<Item = (&'a Source, &'a str, &'a Session, Option<u64>)>,
) -> std::io::Result<()> {
    let Some(path) = path() else { return Ok(()) };
    let saved = Saved {
        schema: SCHEMA,
        msess: env!("CARGO_PKG_VERSION").to_string(),
        entries: entries
            .filter_map(|(src, cursor, s, size)| {
                Some(Entry { source: src.id.clone(), cursor: cursor.to_string(), size, session: s.snapshot()? })
            })
            .collect(),
    };
    let json = serde_json::to_vec(&saved).map_err(std::io::Error::other)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, &path)
}

/// Forget the saved list (the next launch scans everything).
pub fn clear() {
    if let Some(p) = path() {
        let _ = std::fs::remove_file(p);
    }
}
