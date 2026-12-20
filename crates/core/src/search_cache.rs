//! Searchable text of every session, kept on disk so a content search reads
//! small compressed files instead of re-parsing every transcript.
//!
//! One zstd-compressed file per session holds the `Extracted` search form,
//! trimmed to the lines a search looks at (no tool output: most of a
//! session's bytes, and excluded from search by default). `manifest.json`
//! maps each session key to the change cursor its file was built from; a
//! session whose cursor moved is rebuilt on its next search or by the
//! background indexer.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use txcript::search::Extracted;

use crate::titles;

/// Bump with any change to what goes into a cached document.
const SCHEMA: u32 = 1;

#[derive(Default, Serialize, Deserialize)]
struct Manifest {
    schema: u32,
    msess: String,
    /// Session key → cursor its file was built from.
    entries: HashMap<String, String>,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    cursor: String,
    doc: Extracted,
}

pub struct SearchCache {
    dir: Option<PathBuf>,
    manifest: Manifest,
    dirty: bool,
}

/// FNV-1a: a file name for a key that's stable across Rust releases (std's
/// hasher makes no such promise).
fn file_name(key: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}.zst")
}

impl SearchCache {
    #[must_use]
    pub fn open() -> Self {
        let dir = titles::cache_dir().map(|d| d.join("search"));
        let manifest = dir
            .as_ref()
            .and_then(|d| std::fs::read(d.join("manifest.json")).ok())
            .and_then(|b| serde_json::from_slice::<Manifest>(&b).ok())
            .filter(|m| m.schema == SCHEMA && m.msess == env!("CARGO_PKG_VERSION"))
            .unwrap_or_default();
        Self { dir, manifest, dirty: false }
    }

    /// The cursor a session's cached document was built from.
    #[must_use]
    pub fn cursor(&self, key: &str) -> Option<&str> {
        self.manifest.entries.get(key).map(String::as_str)
    }

    /// Whether `key`'s document is cached for exactly this cursor.
    #[must_use]
    pub fn fresh(&self, key: &str, cursor: &str) -> bool {
        !cursor.is_empty() && self.cursor(key) == Some(cursor)
    }

    #[must_use]
    pub fn dir(&self) -> Option<PathBuf> {
        self.dir.clone()
    }

    /// Record a document written with [`write`].
    pub fn note(&mut self, key: String, cursor: String) {
        self.manifest.entries.insert(key, cursor);
        self.dirty = true;
    }

    /// Drop documents for sessions that no longer exist.
    pub fn retain(&mut self, keys: &HashSet<&str>) {
        let gone: Vec<String> =
            self.manifest.entries.keys().filter(|k| !keys.contains(k.as_str())).cloned().collect();
        for key in gone {
            if let Some(dir) = &self.dir {
                let _ = std::fs::remove_file(dir.join(file_name(&key)));
            }
            self.manifest.entries.remove(&key);
            self.dirty = true;
        }
    }

    /// Persist the manifest if it changed.
    pub fn save(&mut self) {
        let Some(dir) = &self.dir else { return };
        if !self.dirty {
            return;
        }
        self.manifest.schema = SCHEMA;
        self.manifest.msess = env!("CARGO_PKG_VERSION").to_string();
        let Ok(json) = serde_json::to_vec(&self.manifest) else { return };
        let path = dir.join("manifest.json");
        let tmp = dir.join("manifest.json.tmp");
        if std::fs::create_dir_all(dir).is_ok() && std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
            self.dirty = false;
        }
    }

    /// Forget every cached document.
    pub fn clear(&mut self) {
        if let Some(dir) = &self.dir {
            let _ = std::fs::remove_dir_all(dir);
        }
        self.manifest = Manifest::default();
        self.dirty = false;
    }
}

/// Read one cached document, if its file holds exactly this cursor.
#[must_use]
pub fn read(dir: &std::path::Path, key: &str, cursor: &str) -> Option<Extracted> {
    let bytes = std::fs::read(dir.join(file_name(key))).ok()?;
    let json = zstd::decode_all(&bytes[..]).ok()?;
    let stored: Stored = serde_json::from_slice(&json).ok()?;
    (stored.cursor == cursor).then_some(stored.doc)
}

/// Write one document (atomically). Callers then [`SearchCache::note`] it.
#[must_use]
pub fn write(dir: &std::path::Path, key: &str, cursor: &str, doc: Extracted) -> Option<Extracted> {
    let stored = Stored { cursor: cursor.to_string(), doc };
    let json = serde_json::to_vec(&stored).ok()?;
    let packed = zstd::encode_all(&json[..], 3).ok()?;
    std::fs::create_dir_all(dir).ok()?;
    let name = file_name(key);
    let tmp = dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp, packed).ok()?;
    std::fs::rename(&tmp, dir.join(name)).ok()?;
    Some(stored.doc)
}
