//! The session library: every local session, addressable by a stable key.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use txcript::common::{Block, Role};
use txcript::local::{self, Session};
use txcript::search::{DocKey, Extracted, Query, Scan};
use txcript::{Common, HarnessId, Span, Transcript};

use crate::agents::{self, AGENTS};
use crate::error::{Error, Result};
use crate::model::{
    AgentInfo, BlockView, ContentHit, HitLine, MessageItem, Page, ProjectInfo, SessionDetail,
    SessionQuery, SessionSummary, TokenTotals, TransferMode, TransferRequest, TransferResult,
};
use crate::titles::{self, TitleCache};
use crate::view;

/// Parsed transcripts kept in memory at once. Everything else is metadata.
pub const TRANSCRIPT_CACHE: usize = 3;
pub const DEFAULT_PAGE: usize = 100;
pub const MAX_PAGE: usize = 500;
const FILES_TOUCHED: usize = 40;

pub struct Library {
    sessions: Vec<Session>,
    keys: HashMap<String, usize>,
    cache: Mutex<VecDeque<(String, Arc<Transcript<Common>>)>>,
    scanned_at: DateTime<Utc>,
    /// Titles derived from first prompts, for sessions their agent never named.
    derived: HashMap<String, String>,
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
    /// Discover every local session. Metadata only; cheap enough to rerun.
    #[must_use]
    pub fn scan() -> Self {
        let mut sessions: Vec<Session> = local::discover()
            .into_iter()
            .filter(|s| agents::spec(s.harness).is_some())
            .collect();
        let needs_codex = sessions.iter().any(|s| s.harness == HarnessId::Codex && s.meta.title.is_none());
        let codex_names = if needs_codex { titles::codex_thread_names() } else { HashMap::new() };
        for s in &mut sessions {
            s.meta.title = s.meta.title.as_deref().and_then(titles::clean);
            if s.meta.title.is_none() && s.harness == HarnessId::Codex {
                s.meta.title = codex_names.get(&s.meta.id).cloned();
            }
        }
        sessions.sort_by_key(|s| std::cmp::Reverse(last_active(s)));
        let mut keys = HashMap::with_capacity(sessions.len());
        for (i, s) in sessions.iter().enumerate() {
            let mut key = key_of(s);
            if keys.contains_key(&key) {
                key = format!("{key}#{i}");
            }
            keys.insert(key, i);
        }
        Self { sessions, keys, cache: Mutex::new(VecDeque::new()), scanned_at: Utc::now(), derived: HashMap::new() }
    }

    /// Re-discover, keeping cached transcripts whose sessions still exist.
    pub fn rescan(&mut self) {
        let old = std::mem::take(&mut *self.cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let derived = std::mem::take(&mut self.derived);
        *self = Self::scan();
        self.derived = derived.into_iter().filter(|(k, _)| self.keys.contains_key(k)).collect();
        let kept: VecDeque<_> = old.into_iter().filter(|(k, _)| self.keys.contains_key(k)).collect();
        *self.cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = kept;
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

    fn key_at(&self, i: usize) -> String {
        self.keys.iter().find(|(_, v)| **v == i).map(|(k, _)| k.clone()).unwrap_or_default()
    }

    fn summarize(&self, i: usize, key: String) -> SessionSummary {
        let s = &self.sessions[i];
        let m = &s.meta;
        let title = m.title.clone().or_else(|| self.derived.get(&key).cloned());
        SessionSummary {
            key,
            agent: s.harness.as_str().to_string(),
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
        }
    }

    // ── listing ─────────────────────────────────────────────────────────

    #[must_use]
    pub fn agents(&self) -> Vec<AgentInfo> {
        let mut counts: HashMap<HarnessId, usize> = HashMap::new();
        for s in &self.sessions {
            *counts.entry(s.harness).or_default() += 1;
        }
        AGENTS
            .iter()
            .filter_map(|spec| {
                let count = counts.get(&spec.id).copied().unwrap_or(0);
                let installed = spec.binary.is_some_and(agents::on_path);
                (spec.primary || count > 0 || installed).then(|| AgentInfo {
                    id: spec.id.as_str().to_string(),
                    name: spec.name.to_string(),
                    writable: spec.writable,
                    installed,
                    session_count: count,
                    primary: spec.primary,
                })
            })
            .collect()
    }

    #[must_use]
    pub fn projects(&self) -> Vec<ProjectInfo> {
        let mut by_cwd: HashMap<&str, ProjectInfo> = HashMap::new();
        for s in &self.sessions {
            let Some(cwd) = s.meta.cwd.as_deref().filter(|c| !c.is_empty()) else { continue };
            let agent = s.harness.as_str();
            let active = last_active(s);
            let p = by_cwd.entry(cwd).or_insert_with(|| ProjectInfo {
                path: cwd.to_string(),
                name: project_name(cwd),
                session_count: 0,
                agents: Vec::new(),
                last_active: None,
            });
            p.session_count += 1;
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
        let matching: Vec<usize> = (0..self.sessions.len())
            .filter(|&i| {
                let s = &self.sessions[i];
                let m = &s.meta;
                agent.is_none_or(|a| s.harness.as_str() == a)
                    && project.is_none_or(|p| m.cwd.as_deref() == Some(p))
                    && needle.as_deref().is_none_or(|n| {
                        hit(m.title.as_deref(), n)
                            || index_to_key.get(&i).and_then(|k| self.derived.get(*k)).is_some_and(|t| t.to_lowercase().contains(n))
                            || hit(m.cwd.as_deref(), n)
                            || hit(Some(&m.id), n)
                            || hit(m.git_branch.as_deref(), n)
                            || hit(m.model.as_deref(), n)
                            || hit(Some(agents::display_name(s.harness)), n)
                    })
            })
            .collect();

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
    pub fn resume_argv(&self, key: &str) -> Result<(Vec<String>, Option<String>)> {
        let s = &self.sessions[self.index(key)?];
        let (bin, mut args) = local::resume_command(s.harness, &s.meta.id);
        args.insert(0, bin);
        Ok((args, s.meta.cwd.clone()))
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
        let mut query = Query::fuzzy(pattern);
        query.hits_per_doc = Some(3);
        let mut scan = Scan::new(&query);
        let index_to_key: HashMap<usize, &String> = self.keys.iter().map(|(k, v)| (*v, k)).collect();
        let mut found: Vec<ContentHit> = Vec::new();
        for (i, s) in self.sessions.iter().enumerate().take(within.max(1)) {
            let Ok(t) = s.read() else { continue };
            let doc = Extracted::new(
                DocKey { harness: s.harness, id: s.meta.id.clone(), source: Some(s.location()) },
                &t,
            );
            drop(t);
            let Some(hit) = scan.search(&doc) else { continue };
            if hit.hits.is_empty() {
                continue;
            }
            found.push(ContentHit {
                key: index_to_key.get(&i).map(|k| (*k).clone()).unwrap_or_default(),
                agent: s.harness.as_str().to_string(),
                title: s.meta.title.clone(),
                project: s.meta.cwd.as_deref().map(project_name),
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
        found.sort_by(|a, b| b.score.cmp(&a.score));
        found.truncate(limit.max(1));
        found
    }

    // ── derived titles ──────────────────────────────────────────────────

    /// Apply cached titles; return `(key, cursor)` for untitled sessions the
    /// cache can't answer, newest first.
    pub fn apply_title_cache(&mut self, cache: &TitleCache) -> Vec<(String, String)> {
        let cursors = local::fingerprints(&self.sessions);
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

    // ── transfer ────────────────────────────────────────────────────────

    /// Write a session (or a message range of it) into another agent as a
    /// new native session it can resume. `Move` removes the original after
    /// the write succeeds.
    ///
    /// # Errors
    /// Unknown key/agent, a read-only or same-agent target, a range that
    /// splits a tool call from its result, or the target store refusing.
    pub fn transfer(&mut self, req: &TransferRequest) -> Result<TransferResult> {
        let i = self.index(&req.key)?;
        let source = self.sessions[i].harness;
        let target = agents::parse(&req.target)?;
        let spec = agents::spec(target).ok_or_else(|| Error::UnknownAgent(req.target.clone()))?;
        if !spec.writable {
            return Err(Error::ReadOnly(spec.name.to_string()));
        }
        if target == source {
            return Err(Error::SameAgent(spec.name.to_string()));
        }

        let t = self.transcript(&req.key)?;
        let mut common = match req.range {
            Some((start, end)) => t
                .crop(&Span(start..end))
                .map_err(|e| Error::Range(format!("{e:?}")))?,
            None => (*t).clone(),
        };
        drop(t);
        let carried = common.body.len();
        prepare_copy(&mut common, target);
        let cwd = common.meta.cwd.clone();

        let written = local::write(target, &common, None)?;
        let (bin, mut args) = local::resume_command(target, &written.id);
        args.insert(0, bin);

        let mut source_removed = false;
        if req.mode == TransferMode::Move {
            self.sessions[i].delete()?;
            source_removed = true;
        }

        self.rescan();
        let key = self
            .sessions
            .iter()
            .position(|s| s.harness == target && s.meta.id == written.id)
            .map(|j| self.key_at(j));

        Ok(TransferResult {
            target: target.as_str().to_string(),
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
/// `txcript continue` does: stores key files by id and shard by date and
/// cwd, so writing under the source's identity could land on the source.
fn prepare_copy(common: &mut Transcript<Common>, target: HarnessId) {
    common.meta.id = match target {
        // Codex stamps rollouts with v7 UUIDs; match the shape.
        HarnessId::Codex => uuid::Uuid::now_v7().to_string(),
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
