//! The agents msess knows about: display names, whether sessions can be
//! written into them, and whether their CLI is installed.

use std::path::PathBuf;

use txcript::HarnessId;

pub struct AgentSpec {
    pub id: HarnessId,
    pub name: &'static str,
    /// The binary that resumes a session, used to tell whether it's installed.
    pub binary: Option<&'static str>,
    /// Sessions can be written into this agent and resumed there.
    pub writable: bool,
    /// Always listed, even with no sessions and no binary on PATH.
    pub primary: bool,
}

/// Local agents only, primary ones first. txcript's live-account sources
/// (Claude Chat, ChatGPT, Cloud Cowork) are deliberately absent.
pub const AGENTS: &[AgentSpec] = &[
    AgentSpec { id: HarnessId::ClaudeCode, name: "Claude Code", binary: Some("claude"), writable: true, primary: true },
    AgentSpec { id: HarnessId::Codex, name: "Codex", binary: Some("codex"), writable: true, primary: true },
    AgentSpec { id: HarnessId::OpenCode, name: "OpenCode", binary: Some("opencode"), writable: true, primary: true },
    AgentSpec { id: HarnessId::Antigravity, name: "Antigravity", binary: Some("agy"), writable: true, primary: true },
    AgentSpec { id: HarnessId::Cursor, name: "Cursor CLI", binary: Some("agent"), writable: true, primary: false },
    AgentSpec { id: HarnessId::CursorDesktop, name: "Cursor", binary: Some("cursor"), writable: true, primary: false },
    AgentSpec { id: HarnessId::Grok, name: "Grok CLI", binary: Some("grok"), writable: true, primary: false },
    AgentSpec { id: HarnessId::Pi, name: "pi", binary: Some("pi"), writable: true, primary: false },
    AgentSpec { id: HarnessId::Campfire, name: "Campfire", binary: Some("campfire"), writable: true, primary: false },
    AgentSpec { id: HarnessId::Fx, name: "fx", binary: Some("fx"), writable: true, primary: false },
    AgentSpec { id: HarnessId::Cowork, name: "Cowork", binary: None, writable: true, primary: false },
    AgentSpec { id: HarnessId::Hermes, name: "Hermes", binary: Some("hermes"), writable: false, primary: false },
    AgentSpec { id: HarnessId::Amp, name: "Amp", binary: Some("amp"), writable: false, primary: false },
];

#[must_use]
pub fn spec(id: HarnessId) -> Option<&'static AgentSpec> {
    AGENTS.iter().find(|a| a.id == id)
}

/// Parse an agent id as the frontend sends it (`"claude_code"`, `"codex"`, …).
///
/// # Errors
/// When the id isn't one of [`AGENTS`].
pub fn parse(id: &str) -> crate::Result<HarnessId> {
    AGENTS
        .iter()
        .find(|a| a.id.as_str() == id)
        .map(|a| a.id)
        .ok_or_else(|| crate::Error::UnknownAgent(id.to_string()))
}

#[must_use]
pub fn display_name(id: HarnessId) -> &'static str {
    spec(id).map_or_else(|| id.as_str(), |s| s.name)
}

/// Whether `binary` resolves on PATH (with PATHEXT on Windows).
#[must_use]
pub fn on_path(binary: &str) -> bool {
    find_on_path(binary).is_some()
}

#[must_use]
pub fn find_on_path(binary: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into())
            .split(';')
            .map(str::to_ascii_lowercase)
            .chain(std::iter::once(String::new()))
            .collect()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(&path).find_map(|dir| {
        exts.iter().find_map(|ext| {
            let candidate = dir.join(format!("{binary}{ext}"));
            candidate.is_file().then_some(candidate)
        })
    })
}
