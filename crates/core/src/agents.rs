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

/// Local agents only, primary ones first. The library's live-account sources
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

// ── sources: an agent, or one account of it ─────────────────────────────

/// Where sessions live and go: an agent, or one account of an agent that
/// supports several (Claude Code via `CLAUDE_CONFIG_DIR`).
#[derive(Debug, Clone)]
pub struct Source {
    /// `claude_code`, `codex`, … or `claude_code:<account>` for extra accounts.
    pub id: String,
    pub harness: HarnessId,
    /// "Claude Code", or "Claude Code · claude2".
    pub name: String,
    /// Account label for non-default accounts (the shell alias, else the dir).
    pub account: Option<String>,
    /// The account's config dir, for non-default accounts.
    pub config_dir: Option<PathBuf>,
}

impl Source {
    fn primary(spec: &AgentSpec) -> Self {
        Self {
            id: spec.id.as_str().to_string(),
            harness: spec.id,
            name: spec.name.to_string(),
            account: None,
            config_dir: None,
        }
    }

    /// Claude Code projects root for a non-default account.
    #[must_use]
    pub fn projects_root(&self) -> Option<PathBuf> {
        self.config_dir.as_ref().map(|d| d.join("projects"))
    }

    /// Environment the agent needs to run as this account.
    #[must_use]
    pub fn env(&self) -> Vec<(String, String)> {
        self.config_dir
            .iter()
            .map(|d| ("CLAUDE_CONFIG_DIR".to_string(), d.to_string_lossy().into_owned()))
            .collect()
    }

    #[must_use]
    pub fn spec(&self) -> &'static AgentSpec {
        spec(self.harness).unwrap_or(&AGENTS[0])
    }
}

/// Every source: each agent once, with extra Claude Code accounts right
/// after the default one.
#[must_use]
pub fn sources() -> Vec<Source> {
    let mut out = Vec::new();
    for spec in AGENTS {
        out.push(Source::primary(spec));
        if spec.id == HarnessId::ClaudeCode {
            for (dir, label) in extra_claude_accounts() {
                out.push(Source {
                    id: format!("claude_code:{label}"),
                    harness: HarnessId::ClaudeCode,
                    name: format!("Claude Code · {label}"),
                    account: Some(label),
                    config_dir: Some(dir),
                });
            }
        }
    }
    out
}

fn canonical(p: &std::path::Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// The config dir the default Claude store reads.
fn default_claude_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|h| h.join(".claude")))
}

/// Claude Code config dirs other than the default, with display labels.
/// Found two ways: `~/.claude*` dirs holding a `projects/` folder, and
/// `CLAUDE_CONFIG_DIR=…` in shell startup files (whose alias names the
/// account, e.g. `alias claude2="CLAUDE_CONFIG_DIR=~/.claude-second claude"`).
#[must_use]
pub fn extra_claude_accounts() -> Vec<(PathBuf, String)> {
    let Some(home) = std::env::home_dir() else { return Vec::new() };
    let default = default_claude_dir().map(|d| canonical(&d));
    let aliases = claude_aliases(&home);

    let mut dirs: Vec<PathBuf> = aliases.iter().map(|(d, _)| d.clone()).collect();
    for entry in std::fs::read_dir(&home).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(".claude") && entry.path().join("projects").is_dir() {
            dirs.push(entry.path());
        }
    }

    let mut seen: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    for dir in dirs {
        let c = canonical(&dir);
        if Some(&c) == default.as_ref() || seen.contains(&c) || !dir.join("projects").is_dir() {
            continue;
        }
        seen.push(c.clone());
        let label = aliases
            .iter()
            .find(|(d, _)| canonical(d) == c)
            .map(|(_, a)| a.clone())
            .unwrap_or_else(|| {
                dir.file_name()
                    .map_or_else(|| "claude".into(), |n| n.to_string_lossy().trim_start_matches('.').to_string())
            });
        out.push((dir, label));
    }
    out
}

/// `(config dir, alias name)` for each `CLAUDE_CONFIG_DIR=` in shell rc files.
fn claude_aliases(home: &std::path::Path) -> Vec<(PathBuf, String)> {
    const FILES: &[&str] =
        &[".zshrc", ".zprofile", ".bashrc", ".bash_profile", ".bash_aliases", ".profile", ".config/fish/config.fish"];
    let mut out = Vec::new();
    for file in FILES {
        let Ok(text) = std::fs::read_to_string(home.join(file)) else { continue };
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some(at) = line.find("CLAUDE_CONFIG_DIR=") else { continue };
            let value: String = line[at + "CLAUDE_CONFIG_DIR=".len()..]
                .trim_start_matches(['"', '\''])
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '"' && *c != '\'' && *c != ';')
                .collect();
            let expanded = value
                .replacen("$HOME", &home.to_string_lossy(), 1)
                .replacen("${HOME}", &home.to_string_lossy(), 1);
            let expanded = match expanded.strip_prefix("~/") {
                Some(rest) => home.join(rest).to_string_lossy().into_owned(),
                None => expanded,
            };
            if expanded.is_empty() || expanded.contains('$') {
                continue;
            }
            let alias = line
                .strip_prefix("alias ")
                .and_then(|rest| rest.split(['=', ' ']).next())
                .filter(|n| !n.is_empty())
                .unwrap_or("claude")
                .to_string();
            out.push((PathBuf::from(expanded), alias));
        }
    }
    out
}

/// The model `target` (an agent id, e.g. `opencode`) will continue a moved
/// session with, when msess can tell. Only OpenCode records it: the first of
/// `recent` in `$XDG_STATE_HOME/opencode/model.json` is the model in use,
/// otherwise `model` in its config.
#[must_use]
pub fn target_model(target: &str) -> Option<crate::model::TargetModel> {
    if target.split(':').next()? != HarnessId::OpenCode.as_str() {
        return None;
    }
    let home = std::env::home_dir()?;
    let dir = |var: &str, fallback: &str| {
        std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.join(fallback))
    };
    let read = |path: PathBuf| -> Option<serde_json::Value> { serde_json::from_slice(&std::fs::read(path).ok()?).ok() };
    let (provider, model) = read(dir("XDG_STATE_HOME", ".local/state").join("opencode/model.json"))
        .and_then(|v| {
            let first = v.get("recent")?.get(0)?;
            Some((first.get("providerID")?.as_str()?.to_string(), first.get("modelID")?.as_str()?.to_string()))
        })
        .or_else(|| {
            let config = dir("XDG_CONFIG_HOME", ".config").join("opencode");
            let v = read(config.join("opencode.json")).or_else(|| read(config.join("config.json")))?;
            let full = v.get("model")?.as_str()?;
            Some(match full.split_once('/') {
                Some((p, m)) => (p.to_string(), m.to_string()),
                None => ("opencode".to_string(), full.to_string()),
            })
        })?;
    let free = is_free(&model);
    Some(crate::model::TargetModel { provider, model, free })
}

/// Free-tier model ids: `…-free`, `…:free`, `…/free` (OpenCode Zen,
/// OpenRouter and similar routers).
fn is_free(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    m == "free" || m.ends_with("-free") || m.ends_with(":free") || m.ends_with("/free")
}

#[cfg(test)]
mod tests {
    #[test]
    fn free_models() {
        for m in ["deepseek-v4.1-flash-free", "nemotron-3.5-super-vl-free", "orcarouter/free", "qwen3:free"] {
            assert!(super::is_free(m), "{m}");
        }
        for m in ["deepseek-v4.1-flash", "glm-5.3", "freestyle-1", "claude-opus-5-5"] {
            assert!(!super::is_free(m), "{m}");
        }
    }
}
