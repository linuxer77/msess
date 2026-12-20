//! msess core: every piece of logic the GUI, CLI, and editor extension share.
//!
//! Built on [`txcript`], which owns the per-agent session formats. This crate
//! adds what an app needs on top: a session library with stable keys, paged
//! and truncated views (so the UI never holds a whole transcript), transfers
//! between agents, and launching an agent in a terminal.
//!
//! Memory rule: listing touches metadata only; transcripts are parsed on
//! demand and at most [`library::TRANSCRIPT_CACHE`] stay resident.

pub mod agents;
pub mod error;
pub mod launch;
pub mod library;
pub mod model;
pub mod titles;
mod view;

pub use error::{Error, Result};
pub use library::Library;
pub use model::*;
pub use txcript::local::resume_command;
