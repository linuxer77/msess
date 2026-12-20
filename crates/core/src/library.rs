//! The session library: every local session, addressable by a stable key.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use txcript::common::{Block, Role};
use txcript::local::{self, Session};
use txcript::search::{DocKey, Extracted, Origin, Query, Scan};
use txcript::{Common, HarnessId, Span, Transcript};

use crate::agents::{self, Source};
use crate::error::{Error, Result};
use crate::index::{self, Found, Known};
use crate::search_cache::{self, SearchCache};
use crate::model::{
    AgentInfo, AnnotationPatch, BlockView, ContentHit, DeleteRequest, DeleteResult, HitLine, MessageItem, Page,
    ProjectInfo, SessionDetail, SessionQuery, SessionSummary, Skipped, SortKey, TagInfo, TokenTotals,
    FitOptions, TransferEstimate, TransferMode, TransferRequest, TransferResult,
};
use crate::notes::Notes;
use crate::storage;
use crate::titles::{self, TitleCache};
use crate::view;
use crate::fit;

/// Parsed transcripts kept in memory at once. Everything else is metadata.
pub const TRANSCRIPT_CACHE: usize = 3;
pub const DEFAULT_PAGE: usize = 100;
pub const MAX_PAGE: usize = 500;
const FILES_TOUCHED: usize = 40;

pub struct Library {
    /// Every agent and agent account sessions can come from or go to.
    sources: Vec<Source>,
    sessions: Vec<Session>,
    /// `origin[i]` indexes `sources` for `sessions[i]`.
    origin: Vec<usize>,
    /// `cursors[i]`: change cursor of `sessions[i]` (empty when unknown).
    cursors: Vec<String>,
    /// `sizes[i]`: bytes on disk of `sessions[i]`, once measured.
    sizes: Vec<Option<u64>>,
    /// The user's pins, tags, notes, and titles (msess's own data).
    notes: Notes,
    keys: HashMap<String, usize>,
    cache: Mutex<VecDeque<(String, Arc<Transcript<Common>>)>>,
    scanned_at: DateTime<Utc>,
    /// Titles derived from first prompts, for sessions their agent never named.
    derived: HashMap<String, String>,
    /// On-disk searchable text, one document per session.
    search: Mutex<SearchCache>,
}

impl Default for Library {
    fn default() -> Self {
        Self::scan()
    }
}

fn key_of(s: &Session) -> String {
    format!("{}|{}", s.harness.as_str(), s.location().trim_matches('"'))
}

fn last_active(s: &Session) -> DateTime<Utc> {
    s.updated_at.unwrap_or(s.meta.timestamp)
}

fn project_name(cwd: &str) -> String {
    std::path::Path::new(cwd)
        .file_name()
        .map_or_else(|| cwd.to_string(), |n| n.to_string_lossy().into_owned())
}

impl Library {
    /// Discover every local session, reading every store in full. Metadata
    /// only. The app prefers [`Library::load_cached`] then [`Library::refresh`].
    #[must_use]
    pub fn scan() -> Self {
        let sources = agents::sources();
        let found = index::discover(&sources, &Known::default());
        Self::build(sources, found)
    }

    /// The session list saved by the last scan, without touching any agent's
    /// store: instant, possibly stale. `None` when there's no usable index.
    #[must_use]
    pub fn load_cached() -> Option<Self> {
        let sources = agents::sources();
        let found = index::load(&sources)?;
        Some(Self::build(sources, found))
    }

    /// For the CLI: the saved list brought up to date (or a full scan when
    /// there is none), then saved again.
    #[must_use]
    pub fn open() -> Self {
        let mut lib = Self::load_cached().unwrap_or_else(|| Self::build(agents::sources(), Vec::new()));
        lib.refresh();
        let _ = lib.save_index();
        lib
    }

    fn build(sources: Vec<Source>, mut found: Vec<Found>) -> Self {
        found.sort_by_key(|f| std::cmp::Reverse(last_active(&f.session)));
        let mut sessions = Vec::with_capacity(found.len());
        let mut origin = Vec::with_capacity(found.len());
        let mut cursors = Vec::with_capacity(found.len());
        let mut sizes = Vec::with_capacity(found.len());
        for f in found {
            sessions.push(f.session);
            origin.push(f.source);
            cursors.push(f.cursor);
            sizes.push(f.size);
        }
        let mut keys = HashMap::with_capacity(sessions.len());
        for (i, s) in sessions.iter().enumerate() {
            let mut key = key_of(s);
            if keys.contains_key(&key) {
                key = format!("{key}#{i}");
            }
            keys.insert(key, i);
        }
        Self {
            sources,
            sessions,
            origin,
            cursors,
            sizes,
            notes: Notes::load(),
            keys,
            cache: Mutex::new(VecDeque::new()),
            scanned_at: Utc::now(),
            derived: HashMap::new(),
            search: Mutex::new(SearchCache::open()),
        }
    }

    /// What this library knows, for an incremental [`index::discover`] run
    /// without holding the library.
    #[must_use]
    pub fn known(&self) -> Known {
        let mut known = Known::default();
        for (i, s) in self.sessions.iter().enumerate() {
            known.insert(&self.source_of(i).id, &self.cursors[i], s, self.sizes[i]);
        }
        known
    }

    /// Replace the session list with a discovery pass, keeping derived titles
    /// and cached transcripts of sessions that didn't change. Returns whether
    /// anything did (a session appeared, vanished, or changed).
    pub fn apply(&mut self, sources: Vec<Source>, found: Vec<Found>) -> bool {
        let before: HashMap<String, String> =
            self.keys.iter().map(|(k, &i)| (k.clone(), self.cursors[i].clone())).collect();
        let old_cache = std::mem::take(&mut *self.cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let derived = std::mem::take(&mut self.derived);
        let search = std::mem::replace(&mut self.search, Mutex::new(SearchCache::open()));
        let notes = std::mem::replace(&mut self.notes, Notes::empty());
        *self = Self::build(sources, found);
        self.search = search;
        self.notes = notes;
        let now: HashMap<&str, &str> =
            self.keys.iter().map(|(k, &i)| (k.as_str(), self.cursors[i].as_str())).collect();
        let changed = before.len() != now.len()
            || before.iter().any(|(k, c)| now.get(k.as_str()).is_none_or(|n| *n != c || c.is_empty()));
        let unchanged = |k: &str| before.get(k).is_some_and(|c| !c.is_empty() && now.get(k) == Some(&c.as_str()));
        self.derived = derived.into_iter().filter(|(k, _)| self.keys.contains_key(k)).collect();
        let kept: VecDeque<_> = old_cache.into_iter().filter(|(k, _)| unchanged(k)).collect();
        *self.cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = kept;
        changed
    }

    /// Bring the list up to date, re-reading only changed sessions.
    pub fn refresh(&mut self) -> bool {
        let sources = agents::sources();
        let found = index::discover(&sources, &self.known());
        self.apply(sources, found)
    }

    /// Re-read every session from scratch, ignoring what was known.
    pub fn rescan(&mut self) {
        let sources = agents::sources();
        let found = index::discover(&sources, &Known::default());
        self.apply(sources, found);
    }

    /// Save the session list for the next launch.
    ///
    /// # Errors
    /// When the cache directory can't be written.
    pub fn save_index(&self) -> std::io::Result<()> {
        index::save(
            self.sessions
                .iter()
                .enumerate()
                .map(|(i, s)| (self.source_of(i), self.cursors[i].as_str(), s, self.sizes[i])),
        )
    }

    #[must_use]
    pub fn scanned_at(&self) -> DateTime<Utc> {
        self.scanned_at
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.sessions.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }

    fn index(&self, key: &str) -> Result<usize> {
        self.keys.get(key).copied().ok_or_else(|| Error::NotFound(key.to_string()))
    }

    fn source_of(&self, i: usize) -> &Source {
        &self.sources[self.origin[i]]
    }

    /// The source (agent or account) with this id.
    ///
    /// # Errors
    /// When no source has that id.
    pub fn source(&self, id: &str) -> Result<&Source> {
        self.sources.iter().find(|s| s.id == id).ok_or_else(|| Error::UnknownAgent(id.to_string()))
    }

    /// argv + environment that resume session `session_id` in source `agent`.
    ///
    /// # Errors
    /// When the source is unknown.
    pub fn resume_in(&self, agent: &str, session_id: &str) -> Result<(Vec<String>, Vec<(String, String)>)> {
        let src = self.source(agent)?;
        let (bin, mut args) = local::resume_command(src.harness, session_id);
        args.insert(0, bin);
        Ok((args, src.env()))
    }

    fn key_at(&self, i: usize) -> String {
        self.keys.iter().find(|(_, v)| **v == i).map(|(k, _)| k.clone()).unwrap_or_default()
    }

    fn summarize(&self, i: usize, key: String) -> SessionSummary {
        let s = &self.sessions[i];
        let m = &s.meta;
        let agent_title = m.title.clone().or_else(|| self.derived.get(&key).cloned());
        let note = self.notes.get(&key).cloned().unwrap_or_default();
        let (title, original_title) = match note.title {
            Some(t) => (Some(t), agent_title),
            None => (agent_title, None),
        };
        let src = self.source_of(i);
        SessionSummary {
            key,
            agent: src.id.clone(),
            harness: s.harness.as_str().to_string(),
            account: src.account.clone(),
            id: m.id.clone(),
            title,
            cwd: m.cwd.clone(),
            project: m.cwd.as_deref().map(project_name),
            git_branch: m.git_branch.clone(),
            model: m.model.clone(),
            started_at: m.timestamp,
            updated_at: s.updated_at,
            location: s.location().trim_matches('"').to_string(),
            parent_id: m.lineage.as_ref().map(|l| l.parent.clone()),
            size: self.sizes[i],
            original_title,
            pinned: note.pinned,
            tags: note.tags,
            note: note.note,
        }
    }

    // ── listing ─────────────────────────────────────────────────────────

    #[must_use]
    pub fn agents(&self) -> Vec<AgentInfo> {
        let mut counts = vec![0usize; self.sources.len()];
        let mut bytes = vec![0u64; self.sources.len()];
        for (i, &o) in self.origin.iter().enumerate() {
            counts[o] += 1;
            bytes[o] += self.sizes[i].unwrap_or(0);
        }
        self.sources
            .iter()
            .enumerate()
            .filter_map(|(i, src)| {
                let spec = src.spec();
                let count = counts[i];
                let installed = spec.binary.is_some_and(agents::on_path);
                // Extra accounts exist because their folder does: always list them.
                let primary = spec.primary || src.account.is_some();
                (primary || count > 0).then(|| AgentInfo {
                    id: src.id.clone(),
                    harness: src.harness.as_str().to_string(),
                    account: src.account.clone(),
                    name: src.name.clone(),
                    writable: spec.writable,
                    installed,
                    session_count: count,
                    primary,
                    bytes: bytes[i],
                })
            })
            .collect()
    }

    #[must_use]
    pub fn projects(&self) -> Vec<ProjectInfo> {
        let mut by_cwd: HashMap<&str, ProjectInfo> = HashMap::new();
        for (i, s) in self.sessions.iter().enumerate() {
            let Some(cwd) = s.meta.cwd.as_deref().filter(|c| !c.is_empty()) else { continue };
            let agent = self.source_of(i).id.as_str();
            let active = last_active(s);
            let p = by_cwd.entry(cwd).or_insert_with(|| ProjectInfo {
                path: cwd.to_string(),
                name: project_name(cwd),
                session_count: 0,
                agents: Vec::new(),
                last_active: None,
                bytes: 0,
            });
            p.session_count += 1;
            p.bytes += self.sizes[i].unwrap_or(0);
            if !p.agents.iter().any(|a| a == agent) {
                p.agents.push(agent.to_string());
            }
            if p.last_active.is_none_or(|t| active > t) {
                p.last_active = Some(active);
            }
        }
        let mut out: Vec<_> = by_cwd.into_values().collect();
        out.sort_by(|a, b| b.last_active.cmp(&a.last_active));
        out
    }

    #[must_use]
    pub fn list(&self, q: &SessionQuery) -> Page<SessionSummary> {
        let agent = q.agent.as_deref().filter(|a| !a.is_empty());
        let project = q.project.as_deref().filter(|p| !p.is_empty());
        let needle = q.text.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(str::to_lowercase);
        let hit = |opt: Option<&str>, n: &str| opt.is_some_and(|v| v.to_lowercase().contains(n));

        let index_to_key: HashMap<usize, &String> = self.keys.iter().map(|(k, v)| (*v, k)).collect();
        let tag = q.tag.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(str::to_lowercase);
        let note_of = |i: usize| index_to_key.get(&i).and_then(|k| self.notes.get(k));
        let mut matching: Vec<usize> = (0..self.sessions.len())
            .filter(|&i| {
                let s = &self.sessions[i];
                let m = &s.meta;
                let note = note_of(i);
                (!q.pinned || note.is_some_and(|n| n.pinned))
                    && tag.as_deref().is_none_or(|t| note.is_some_and(|n| n.tags.iter().any(|x| x == t)))
                    && agent.is_none_or(|a| self.source_of(i).id == a)
                    && project.is_none_or(|p| m.cwd.as_deref() == Some(p))
                    && needle.as_deref().is_none_or(|n| {
                        hit(m.title.as_deref(), n)
                            || index_to_key.get(&i).and_then(|k| self.derived.get(*k)).is_some_and(|t| t.to_lowercase().contains(n))
                            || hit(m.cwd.as_deref(), n)
                            || hit(Some(&m.id), n)
                            || hit(m.git_branch.as_deref(), n)
                            || hit(m.model.as_deref(), n)
                            || hit(Some(&self.source_of(i).name), n)
                            || note.is_some_and(|a| {
                                hit(a.title.as_deref(), n)
                                    || hit(a.note.as_deref(), n)
                                    || a.tags.iter().any(|t| t.contains(n.trim_start_matches('#')))
                            })
                    })
            })
            .collect();
        // `sessions` is already newest-activity first.
        let title_of = |i: usize| {
            note_of(i)
                .and_then(|n| n.title.clone())
                .or_else(|| self.sessions[i].meta.title.clone())
                .or_else(|| index_to_key.get(&i).and_then(|k| self.derived.get(*k)).cloned())
                .map(|t| t.to_lowercase())
        };
        match q.sort {
            SortKey::Recent => {}
            SortKey::Oldest => matching.reverse(),
            SortKey::Started => matching.sort_by_key(|&i| std::cmp::Reverse(self.sessions[i].meta.timestamp)),
            SortKey::Size => matching.sort_by_key(|&i| std::cmp::Reverse(self.sizes[i])),
            SortKey::Title => matching.sort_by_cached_key(|&i| (title_of(i).is_none(), title_of(i))),
        }
        // Pinned sessions lead the default view (stable: order kept within).
        if q.sort == SortKey::Recent {
            matching.sort_by_key(|&i| !note_of(i).is_some_and(|n| n.pinned));
        }

        let limit = match q.limit {
            0 => DEFAULT_PAGE,
            n => n.min(MAX_PAGE),
        };
        let total = matching.len();
        let items = matching
            .into_iter()
            .skip(q.offset)
            .take(limit)
            .map(|i| self.summarize(i, index_to_key.get(&i).map(|k| (*k).clone()).unwrap_or_default()))
            .collect();
        Page { items, total, offset: q.offset }
    }

    /// # Errors
    /// When the key is unknown.
    pub fn summary(&self, key: &str) -> Result<SessionSummary> {
        let i = self.index(key)?;
        Ok(self.summarize(i, key.to_string()))
    }

    /// argv that resumes a session in its own agent, plus its cwd.
    ///
    /// # Errors
    /// When the key is unknown.
    /// argv, cwd, and environment (e.g. `CLAUDE_CONFIG_DIR` for a second
    /// Claude account) that resume a session in its own agent.
    pub fn resume_argv(&self, key: &str) -> Result<(Vec<String>, Option<String>, Vec<(String, String)>)> {
        let i = self.index(key)?;
        let s = &self.sessions[i];
        let (argv, env) = self.resume_in(&self.source_of(i).id, &s.meta.id)?;
        Ok((argv, s.meta.cwd.clone(), env))
    }

    // ── reading ─────────────────────────────────────────────────────────

    /// The parsed transcript, through a small LRU cache.
    ///
    /// # Errors
    /// When the key is unknown or the session fails to parse.
    pub fn transcript(&self, key: &str) -> Result<Arc<Transcript<Common>>> {
        {
            let mut cache = self.cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(pos) = cache.iter().position(|(k, _)| k == key) {
                let entry = cache.remove(pos).expect("position is in range");
                let t = Arc::clone(&entry.1);
                cache.push_front(entry);
                return Ok(t);
            }
        }
        let i = self.index(key)?;
        // Parse outside the lock: big sessions take a moment.
        let t = Arc::new(self.sessions[i].read()?);
        let mut cache = self.cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        cache.retain(|(k, _)| k != key);
        cache.push_front((key.to_string(), Arc::clone(&t)));
        cache.truncate(TRANSCRIPT_CACHE);
        Ok(t)
    }

    /// # Errors
    /// When the key is unknown or the session fails to parse.
    pub fn detail(&self, key: &str) -> Result<SessionDetail> {
        let summary = self.summary(key)?;
        let t = self.transcript(key)?;
        let mut tokens = TokenTotals::default();
        let mut models: Vec<String> = Vec::new();
        let mut prompt_count = 0;
        let mut tool_call_count = 0;
        for m in &t.body {
            if let Some(u) = &m.usage {
                tokens.input += u.input_tokens;
                tokens.output += u.output_tokens;
                tokens.cache_read += u.cache_read_input_tokens.unwrap_or(0);
            }
            if let Some(model) = &m.model
                && !models.contains(model)
            {
                models.push(model.clone());
            }
            let has_text = m.content.iter().any(|b| matches!(b, Block::Text { text } if !text.trim().is_empty()));
            let has_result = m.content.iter().any(|b| matches!(b, Block::ToolResult { .. }));
            if m.role == Role::User && has_text && !has_result {
                prompt_count += 1;
            }
            tool_call_count += m.content.iter().filter(|b| matches!(b, Block::ToolUse { .. })).count();
        }
        let mut seen = HashSet::new();
        let files_touched = t
            .body
            .iter()
            .rev()
            .flat_map(|m| m.content.iter().rev())
            .filter_map(|b| match b {
                Block::ToolUse { tool, .. } => view::touched_file(tool),
                _ => None,
            })
            .filter(|f| seen.insert(*f))
            .take(FILES_TOUCHED)
            .map(str::to_string)
            .collect();
        Ok(SessionDetail {
            summary,
            message_count: t.body.len(),
            prompt_count,
            tool_call_count,
            tokens,
            models,
            first_at: t.body.first().map(|m| m.timestamp),
            last_at: t.body.last().map(|m| m.timestamp),
            files_touched,
        })
    }

    /// A page of display-ready messages.
    ///
    /// # Errors
    /// When the key is unknown or the session fails to parse.
    pub fn messages(&self, key: &str, offset: usize, limit: usize) -> Result<Page<MessageItem>> {
        let t = self.transcript(key)?;
        let limit = if limit == 0 { DEFAULT_PAGE } else { limit.min(MAX_PAGE) };
        let items = t
            .body
            .iter()
            .enumerate()
            .skip(offset)
            .take(limit)
            .map(|(index, m)| MessageItem {
                index,
                role: match m.role {
                    Role::User => "user",
                    Role::Assistant => "assistant",
                },
                timestamp: m.timestamp,
                model: m.model.clone(),
                blocks: m.content.iter().map(view::block).collect::<Vec<BlockView>>(),
            })
            .collect();
        Ok(Page { items, total: t.body.len(), offset })
    }

    /// The untruncated text of one block.
    ///
    /// # Errors
    /// When the key, message, or block doesn't exist.
    pub fn block_full(&self, key: &str, message: usize, block: usize) -> Result<String> {
        let t = self.transcript(key)?;
        t.body
            .get(message)
            .and_then(|m| m.content.get(block))
            .map(view::block_full)
            .ok_or_else(|| Error::NotFound(format!("{key} message {message} block {block}")))
    }

    // ── search ──────────────────────────────────────────────────────────

    /// Fuzzy full-text search across session contents. Each transcript is
    /// parsed, scanned, and dropped, so memory follows the largest session.
    /// `within` limits the scan to the newest N sessions.
    #[must_use]
    pub fn search_content(&self, pattern: &str, limit: usize, within: usize) -> Vec<ContentHit> {
        if pattern.trim().is_empty() {
            return Vec::new();
        }
        // Exact phrase, case-insensitive unless the pattern has capitals:
        // fuzzy matching over whole transcripts matches nearly every session.
        let mut query = Query::substring(pattern.trim());
        query.hits_per_doc = Some(3);
        let (dir, manifest) = {
            let c = self.search.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            (c.dir(), self.keys.keys().filter_map(|k| Some((k.clone(), c.cursor(k)?.to_string()))).collect::<HashMap<_, _>>())
        };
        let index_to_key: HashMap<usize, &String> = self.keys.iter().map(|(k, v)| (*v, k)).collect();
        let todo: Vec<usize> = (0..self.sessions.len().min(within.max(1))).collect();
        let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get).min(8);
        let chunk = todo.len().div_ceil(threads).max(1);
        let (mut found, written): (Vec<ContentHit>, Vec<(String, String)>) = std::thread::scope(|scope| {
            let handles: Vec<_> = todo
                .chunks(chunk)
                .map(|part| {
                    let (query, dir, manifest, index_to_key) = (&query, &dir, &manifest, &index_to_key);
                    scope.spawn(move || {
                        let mut scan = Scan::new(query);
                        let mut hits = Vec::new();
                        let mut written = Vec::new();
                        for &i in part {
                            let Some(key) = index_to_key.get(&i) else { continue };
                            let cursor = &self.cursors[i];
                            let cached = (!cursor.is_empty() && manifest.get(*key) == Some(cursor))
                                .then(|| dir.as_deref().and_then(|d| search_cache::read(d, key, cursor)))
                                .flatten();
                            let doc = match cached {
                                Some(doc) => doc,
                                None => {
                                    let Some(doc) = self.extract(i) else { continue };
                                    match dir.as_deref().filter(|_| !cursor.is_empty()) {
                                        Some(d) => match search_cache::write(d, key, cursor, doc) {
                                            Some(doc) => {
                                                written.push(((*key).clone(), cursor.clone()));
                                                doc
                                            }
                                            None => continue,
                                        },
                                        None => doc,
                                    }
                                }
                            };
                            let Some(hit) = scan.search(&doc) else { continue };
                            if hit.hits.is_empty() {
                                continue;
                            }
                            hits.push(ContentHit {
                                key: (*key).clone(),
                                agent: self.source_of(i).id.clone(),
                                title: self.sessions[i].meta.title.clone().or_else(|| self.derived.get(*key).cloned()),
                                project: self.sessions[i].meta.cwd.as_deref().map(project_name),
                                score: hit.score,
                                lines: hit
                                    .hits
                                    .into_iter()
                                    .map(|h| HitLine {
                                        message: (!h.span.0.is_empty()).then_some(h.span.0.start),
                                        text: view::clip(&h.line, 300).0,
                                        highlights: h.highlights.into_iter().map(|r| (r.start, r.end)).collect(),
                                    })
                                    .collect(),
                            });
                        }
                        (hits, written)
                    })
                })
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).fold((Vec::new(), Vec::new()), |mut acc, (h, w)| {
                acc.0.extend(h);
                acc.1.extend(w);
                acc
            })
        });
        if !written.is_empty() {
            let mut c = self.search.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            for (k, cur) in written {
                c.note(k, cur);
            }
            c.save();
        }
        // Most matching lines first, then most recently active.
        let order: HashMap<&str, usize> = self.keys.iter().map(|(k, &i)| (k.as_str(), i)).collect();
        found.sort_by_key(|h| (std::cmp::Reverse(h.lines.len()), order.get(h.key.as_str()).copied().unwrap_or(usize::MAX)));
        found.truncate(limit.max(1));
        found
    }

    /// One session's searchable text, parsed fresh (bypassing the transcript
    /// cache) and trimmed to what a search reads.
    fn extract(&self, i: usize) -> Option<Extracted> {
        let s = &self.sessions[i];
        let t = s.read().ok()?;
        let mut doc = Extracted::new(
            DocKey { harness: s.harness, id: s.meta.id.clone(), source: Some(s.location()) },
            &t,
        );
        drop(t);
        doc.retain_origins(&Origin::DEFAULT);
        Some(doc)
    }

    /// Sessions whose searchable text isn't cached for their current cursor,
    /// newest first: the background indexer's work list.
    #[must_use]
    pub fn search_todo(&self) -> Vec<String> {
        let c = self.search.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut todo: Vec<(usize, String)> = self
            .keys
            .iter()
            .filter(|&(k, &i)| !self.cursors[i].is_empty() && !c.fresh(k, &self.cursors[i]))
            .map(|(k, &i)| (i, k.clone()))
            .collect();
        todo.sort_unstable();
        todo.into_iter().map(|(_, k)| k).collect()
    }

    /// Cache one session's searchable text (the background indexer's step).
    pub fn index_for_search(&self, key: &str) -> bool {
        let Ok(i) = self.index(key) else { return false };
        let cursor = self.cursors[i].clone();
        let Some(dir) = self.search.lock().unwrap_or_else(std::sync::PoisonError::into_inner).dir() else {
            return false;
        };
        let Some(doc) = self.extract(i) else { return false };
        if search_cache::write(&dir, key, &cursor, doc).is_none() {
            return false;
        }
        self.search.lock().unwrap_or_else(std::sync::PoisonError::into_inner).note(key.to_string(), cursor);
        true
    }

    /// Save the search manifest and drop documents of sessions that are gone.
    pub fn finish_search_index(&self) {
        let mut c = self.search.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        c.retain(&self.keys());
        c.save();
    }

    /// Forget every saved list and search document; the next scan rebuilds them.
    pub fn clear_caches(&self) {
        index::clear();
        self.search.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
    }

    // ── derived titles ──────────────────────────────────────────────────

    /// Apply cached titles; return `(key, cursor)` for untitled sessions the
    /// cache can't answer, newest first.
    pub fn apply_title_cache(&mut self, cache: &TitleCache) -> Vec<(String, String)> {
        let cursors = &self.cursors;
        let index_to_key: HashMap<usize, String> = self.keys.iter().map(|(k, v)| (*v, k.clone())).collect();
        let mut todo = Vec::new();
        for (i, s) in self.sessions.iter().enumerate() {
            if s.meta.title.is_some() {
                continue;
            }
            let Some(key) = index_to_key.get(&i) else { continue };
            let cursor = cursors.get(i).cloned().unwrap_or_default();
            match cache.get(key, &cursor) {
                // An empty entry: derived before, nothing human in it.
                Some("") => {}
                Some(t) => {
                    self.derived.insert(key.clone(), t.to_string());
                }
                None => todo.push((key.clone(), cursor)),
            }
        }
        todo
    }

    /// Parse one session (bypassing the transcript cache) for its first prompt.
    #[must_use]
    pub fn derive_title(&self, key: &str) -> Option<String> {
        let i = self.index(key).ok()?;
        let t = self.sessions[i].read().ok()?;
        titles::first_prompt(&t)
    }

    pub fn set_derived_title(&mut self, key: String, title: String) {
        if !title.is_empty() && self.keys.contains_key(&key) {
            self.derived.insert(key, title);
        }
    }

    /// Derive and cache titles for every untitled session, synchronously.
    /// The app does this in chunks in the background instead.
    pub fn fill_titles(&mut self) {
        let Some(path) = titles::cache_path() else { return };
        let mut cache = TitleCache::load(&path);
        for (key, cursor) in self.apply_title_cache(&cache) {
            let title = self.derive_title(&key).unwrap_or_default();
            cache.insert(key.clone(), cursor, title.clone());
            self.set_derived_title(key, title);
        }
        cache.retain_keys(&self.keys());
        let _ = cache.save(&path);
    }

    #[must_use]
    pub fn keys(&self) -> HashSet<&str> {
        self.keys.keys().map(String::as_str).collect()
    }

    // ── annotations ─────────────────────────────────────────────────────

    /// Change a session's pins, tags, note, or title (msess's own data).
    ///
    /// # Errors
    /// Unknown key, or the data directory can't be written.
    pub fn annotate(&mut self, key: &str, patch: &AnnotationPatch) -> Result<SessionSummary> {
        let i = self.index(key)?;
        self.notes.apply(key, patch)?;
        Ok(self.summarize(i, key.to_string()))
    }

    /// Every tag on a session that still exists, most used first.
    #[must_use]
    pub fn tags(&self) -> Vec<TagInfo> {
        let mut out: Vec<TagInfo> = self
            .notes
            .tags(&|k| self.keys.contains_key(k))
            .into_iter()
            .map(|(name, count)| TagInfo { name, count })
            .collect();
        out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        out
    }

    // ── disk usage and deletion ─────────────────────────────────────────

    /// Database-backed sessions (OpenCode) not yet measured: the background
    /// pass measures them, since reading their rows takes a while.
    #[must_use]
    pub fn unmeasured(&self) -> Vec<(String, String)> {
        (0..self.sessions.len())
            .filter(|&i| self.sizes[i].is_none() && self.sessions[i].file().is_none())
            .filter(|&i| self.sessions[i].harness == HarnessId::OpenCode)
            .map(|i| (self.key_at(i), self.sessions[i].meta.id.clone()))
            .collect()
    }

    /// Record sizes measured by [`storage::opencode_sizes`], keyed by session key.
    pub fn set_sizes(&mut self, sizes: &HashMap<String, u64>) {
        for (key, &n) in sizes {
            if let Some(&i) = self.keys.get(key) {
                self.sizes[i] = Some(n);
            }
        }
    }

    /// Remove sessions: to the system trash unless `permanent`. Sessions
    /// written to in the last few minutes are skipped unless `force` (their
    /// agent may still have them open). OpenCode sessions are archived
    /// (trash) or deleted with `opencode session delete` (permanent).
    ///
    /// # Errors
    /// Never for one session's failure (that's reported in `skipped`).
    pub fn delete(&mut self, req: &DeleteRequest) -> Result<DeleteResult> {
        const ACTIVE_WINDOW: chrono::TimeDelta = chrono::TimeDelta::minutes(2);
        let now = Utc::now();
        let mut deleted = Vec::new();
        let mut skipped = Vec::new();
        let mut freed = 0u64;
        let mut seen = HashSet::new();
        for key in &req.keys {
            if !seen.insert(key.as_str()) {
                continue;
            }
            let Ok(i) = self.index(key) else {
                skipped.push(Skipped { key: key.clone(), reason: "no longer exists".into() });
                continue;
            };
            let s = &self.sessions[i];
            if !req.force && s.updated_at.is_some_and(|t| now - t < ACTIVE_WINDOW) {
                skipped.push(Skipped { key: key.clone(), reason: "written to in the last 2 minutes; it may still be open".into() });
                continue;
            }
            let outcome = match s.file() {
                Some(file) => {
                    let paths = storage::owned_paths(s.harness, file);
                    let size: u64 = paths.iter().map(|p| storage::tree_size(p)).sum();
                    storage::remove_paths(&paths, req.permanent).map(|()| size)
                }
                None if s.harness == HarnessId::OpenCode && req.permanent => {
                    storage::opencode_delete(&s.meta.id).map(|()| self.sizes[i].unwrap_or(0))
                }
                // OpenCode's own reversible removal; nothing is freed.
                None => s.delete().map(|()| 0).map_err(Error::from),
            };
            match outcome {
                Ok(n) => {
                    freed += n;
                    deleted.push(key.clone());
                }
                Err(e) => skipped.push(Skipped { key: key.clone(), reason: e.to_string() }),
            }
        }
        if !deleted.is_empty() {
            self.notes.forget(&deleted);
            self.refresh();
            let _ = self.save_index();
        }
        Ok(DeleteResult { deleted, freed, skipped })
    }

    // ── transfer ────────────────────────────────────────────────────────

    /// The session (or a range of it) as a copy would carry it.
    fn fitted(&self, key: &str, i: usize, range: Option<(usize, usize)>, options: &FitOptions) -> Result<Transcript<Common>> {
        let compaction = match (range, options.from_compaction, self.sessions[i].harness) {
            (None, true, HarnessId::ClaudeCode) => self.sessions[i].file().and_then(fit::claude_compaction),
            _ => None,
        };
        let t = self.transcript(key)?;
        let mut common = match range {
            Some((start, end)) => t
                .crop(&Span(start..end))
                .map_err(|e| Error::Range(format!("{e:?}")))?,
            None => (*t).clone(),
        };
        drop(t);
        if let Some(c) = compaction {
            fit::start_at(&mut common, c);
        }
        fit::apply(&mut common, options);
        Ok(common)
    }

    /// What moving a session to another agent with `options` would carry.
    ///
    /// # Errors
    /// Unknown key or a range that splits a tool call from its result.
    pub fn estimate_transfer(
        &self,
        key: &str,
        range: Option<(usize, usize)>,
        options: &FitOptions,
    ) -> Result<TransferEstimate> {
        let i = self.index(key)?;
        let source = fit::measure(&self.transcript(key)?.body);
        let mut common = self.fitted(key, i, range, options)?;
        // Estimated as a move to another agent: reasoning doesn't carry.
        let harness = self.sessions[i].harness;
        prepare_copy(&mut common, true, harness);
        let carried = fit::measure(&common.body);
        Ok(TransferEstimate {
            tokens: carried.tokens,
            source_tokens: source.tokens,
            messages: common.body.len(),
            tool_calls: carried.tool_calls,
            images: carried.images,
        })
    }

    /// Write a session (or a message range of it) into another agent as a
    /// new native session it can resume. `Move` removes the original after
    /// the write succeeds.
    ///
    /// # Errors
    /// Unknown key/agent, a read-only or same-agent target, a range that
    /// splits a tool call from its result, or the target store refusing.
    pub fn transfer(&mut self, req: &TransferRequest) -> Result<TransferResult> {
        let i = self.index(&req.key)?;
        let from = self.source_of(i).id.clone();
        let to = self.source(&req.target)?.clone();
        let spec = to.spec();
        if !spec.writable {
            return Err(Error::ReadOnly(to.name.clone()));
        }
        // Moving between two accounts of the same agent is fine; moving a
        // session onto the very store it lives in is not.
        if to.id == from {
            return Err(Error::SameAgent(to.name.clone()));
        }
        let target = to.harness;

        let options = if req.full_history { FitOptions::full() } else { req.fit.clone().unwrap_or_default() };
        let mut common = self.fitted(&req.key, i, req.range, &options)?;
        prepare_copy(&mut common, self.sessions[i].harness != target, target);
        let carried = common.body.len();
        let cwd = common.meta.cwd.clone();

        let root = to.projects_root();
        let written = local::write(target, &common, root.as_deref())?;
        let (argv, env) = self.resume_in(&to.id, &written.id)?;
        // Shown to the user as a copyable command: `VAR=value cmd …`.
        let args: Vec<String> = env.iter().map(|(k, v)| format!("{k}={v}")).chain(argv).collect();

        let mut source_removed = false;
        if req.mode == TransferMode::Move {
            self.sessions[i].delete()?;
            source_removed = true;
        }

        // Only the written (and, for a move, removed) session changed.
        self.refresh();
        let _ = self.save_index();
        let key = (0..self.sessions.len())
            .find(|&j| self.source_of(j).id == to.id && self.sessions[j].meta.id == written.id)
            .map(|j| self.key_at(j));
        if let Some(new_key) = &key {
            self.notes.carry(&req.key, new_key, req.mode == TransferMode::Move);
        }

        Ok(TransferResult {
            target: to.id.clone(),
            id: written.id,
            key,
            location: written.location.trim_matches('"').to_string(),
            resume_command: args,
            cwd,
            source_removed,
            messages_carried: carried,
        })
    }
}

/// Give a to-be-written copy its own identity and a usable cwd, as
/// the library's own continue command does: stores key files by id and shard by date and
/// cwd, so writing under the source's identity could land on the source.
///
/// Reasoning only survives a copy within the same agent (another account):
/// providers sign or encrypt it, and the target's API rejects reasoning it
/// can't verify (Codex's compaction fails with `unsupported_persisted_item_context`;
/// Claude rejects unsigned thinking blocks). Across agents it is dropped,
/// along with turns left empty.
fn prepare_copy(common: &mut Transcript<Common>, cross_agent: bool, target: HarnessId) {
    if cross_agent {
        for message in &mut common.body {
            // The source's token counts: a target reads them as its own
            // context use and may compact at once.
            message.usage = None;
            message.content.retain(|b| !matches!(b, Block::Thinking { .. }));
        }
        common.body.retain(|m| !m.content.is_empty());
    }
    // A tool call with no result (a session copied while its agent was
    // mid-call) is rejected by the target's API on the next request.
    let answered: std::collections::HashSet<String> = common
        .body
        .iter()
        .flat_map(|m| &m.content)
        .filter_map(|b| match b {
            Block::ToolResult { tool_use_id, .. } => Some(tool_use_id.clone()),
            _ => None,
        })
        .collect();
    for message in &mut common.body {
        message.content.retain(|b| !matches!(b, Block::ToolUse { id, .. } if !answered.contains(id)));
    }
    common.body.retain(|m| !m.content.is_empty());
    common.meta.id = match target {
        // Codex stamps rollouts with v7 UUIDs; match the shape.
        HarnessId::Codex => uuid::Uuid::now_v7().to_string(),
        // OpenCode's own id shape: its gateway refuses others (free models
        // answer "free usage limit reached").
        HarnessId::OpenCode => txcript::harness::opencode::new_session_id(),
        _ => uuid::Uuid::new_v4().to_string(),
    };
    common.meta.timestamp = Utc::now();
    // Lineage points at a session in the *same* harness; it doesn't carry.
    common.meta.lineage = None;
    let usable = common
        .meta
        .cwd
        .as_deref()
        .is_some_and(|c| !c.is_empty() && std::path::Path::new(c).is_dir());
    if !usable && let Some(home) = std::env::home_dir() {
        common.meta.cwd = Some(home.to_string_lossy().into_owned());
    }
}
