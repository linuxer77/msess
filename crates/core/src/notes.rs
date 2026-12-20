//! The user's own annotations on sessions: pins, tags, a note, and a title
//! of their choosing. Stored only by msess (in its data directory), never in
//! an agent's files, so renaming in msess doesn't rename anything in Claude
//! Code or Codex.
//!
//! Keyed by session key. A session moved with msess carries its annotations
//! to the new key; one deleted with msess drops them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::AnnotationPatch;
use crate::titles;

/// Longest title, note, and tag kept, in characters.
const TITLE_CHARS: usize = 200;
const NOTE_CHARS: usize = 4000;
const TAG_CHARS: usize = 40;
const MAX_TAGS: usize = 20;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Annotation {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

impl Annotation {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    version: u32,
    sessions: BTreeMap<String, Annotation>,
}

pub struct Notes {
    path: Option<PathBuf>,
    map: BTreeMap<String, Annotation>,
}

fn clip(s: &str, max: usize) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.chars().take(max).collect())
}

/// Tags are short, single-line, lowercase, and unique.
#[must_use]
pub fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    tags.iter()
        .filter_map(|t| {
            let t: String = t.split_whitespace().collect::<Vec<_>>().join("-").to_lowercase();
            clip(t.trim_start_matches('#'), TAG_CHARS)
        })
        .filter(|t| seen.insert(t.clone()))
        .take(MAX_TAGS)
        .collect()
}

impl Notes {
    #[must_use]
    pub fn path() -> Option<PathBuf> {
        titles::data_dir().map(|d| d.join("annotations.json"))
    }

    /// Load from disk; an unreadable file starts empty but is never
    /// overwritten until the next successful change (see `save`).
    #[must_use]
    pub fn load() -> Self {
        let path = Self::path();
        let map = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<Saved>(&b).ok())
            .map(|s| s.sessions)
            .unwrap_or_default();
        Self { path, map }
    }

    /// No annotations and no file behind them (a placeholder while swapping).
    #[must_use]
    pub fn empty() -> Self {
        Self { path: None, map: BTreeMap::new() }
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Annotation> {
        self.map.get(key)
    }

    /// Apply a change and save. Returns the session's annotation afterwards.
    ///
    /// # Errors
    /// When the data directory can't be written.
    pub fn apply(&mut self, key: &str, patch: &AnnotationPatch) -> std::io::Result<Annotation> {
        let mut a = self.map.get(key).cloned().unwrap_or_default();
        if let Some(p) = patch.pinned {
            a.pinned = p;
        }
        if let Some(tags) = &patch.tags {
            a.tags = normalize_tags(tags);
        }
        if let Some(note) = &patch.note {
            a.note = note.as_deref().and_then(|n| clip(n, NOTE_CHARS));
        }
        if let Some(title) = &patch.title {
            a.title = title.as_deref().and_then(|t| clip(&t.split_whitespace().collect::<Vec<_>>().join(" "), TITLE_CHARS));
        }
        if a.is_empty() {
            self.map.remove(key);
        } else {
            self.map.insert(key.to_string(), a.clone());
        }
        self.save()?;
        Ok(a)
    }

    /// Give `to` the annotations of `from` (after a move or copy). `pinned`
    /// carries only on a move.
    pub fn carry(&mut self, from: &str, to: &str, moved: bool) {
        let Some(mut a) = self.map.get(from).cloned() else { return };
        if moved {
            self.map.remove(from);
        } else {
            a.pinned = false;
        }
        if !a.is_empty() {
            self.map.insert(to.to_string(), a);
        }
        let _ = self.save();
    }

    /// Forget annotations of deleted sessions.
    pub fn forget(&mut self, keys: &[String]) {
        let before = self.map.len();
        for k in keys {
            self.map.remove(k);
        }
        if self.map.len() != before {
            let _ = self.save();
        }
    }

    /// Every tag with its count among `live` keys (annotations of sessions
    /// that no longer exist aren't counted).
    #[must_use]
    pub fn tags(&self, live: &dyn Fn(&str) -> bool) -> Vec<(String, usize)> {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for (k, a) in &self.map {
            if live(k) {
                for t in &a.tags {
                    *counts.entry(t).or_default() += 1;
                }
            }
        }
        counts.into_iter().map(|(t, n)| (t.to_string(), n)).collect()
    }

    fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else { return Ok(()) };
        let saved = Saved { version: 1, sessions: self.map.clone() };
        let json = serde_json::to_vec_pretty(&saved).map_err(std::io::Error::other)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)
    }
}
