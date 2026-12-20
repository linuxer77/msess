//! msess core: every piece of logic the GUI, CLI, and editor extension share.
//!
//! The per-agent session formats live in the vendored library (see NOTICE). This crate
//! adds what an app needs on top: a session library with stable keys, paged
//! and truncated views (so the UI never holds a whole transcript), transfers
//! between agents, and launching an agent in a terminal.
//!
//! Memory rule: listing touches metadata only; transcripts are parsed on
//! demand and at most [`library::TRANSCRIPT_CACHE`] stay resident.

pub mod agents;
pub mod error;
mod fit;
pub mod index;
pub mod search_cache;
pub mod launch;
pub mod library;
pub mod model;
pub mod notes;
pub mod storage;
pub mod titles;
mod view;

pub use error::{Error, Result};
pub use library::Library;
pub use model::*;
pub use txcript::local::resume_command;

/// Hand freed heap memory back to the OS. glibc keeps freed pages after a
/// burst of parsing (the startup scan, the title job, a full-text search),
/// which would otherwise sit in the app's RSS for its whole lifetime.
/// No-op outside glibc Linux.
pub fn release_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[allow(unsafe_code)]
    // SAFETY: malloc_trim only returns unused pages; no Rust invariants involved.
    unsafe {
        libc::malloc_trim(0);
    }
}
