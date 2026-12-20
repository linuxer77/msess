//! Fitting a session for continuing in another agent.
//!
//! An agent's session file keeps far more than the agent was working from:
//! Claude Code compacts long sessions into a summary but leaves the history
//! before it in the file, and old tool output (file dumps, build logs,
//! screenshots) is most of any long session. Carried verbatim, all of it is
//! re-sent on the first request in the target, uncached. [`FitOptions`]
//! decides what a copy keeps.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::Path;

use chrono::{DateTime, Utc};
use serde_json::Value;
use txcript::common::{Block, Message, Role, ToolOutput};
use txcript::{Common, Transcript};

use crate::model::FitOptions;

/// Rough tokens an image costs a model (a screenshot-sized one).
const IMAGE_TOKENS: u64 = 1_600;

pub struct Compaction {
    at: DateTime<Utc>,
    summary: String,
}

/// The last compaction summary in a Claude Code session file, if any.
pub fn claude_compaction(path: &Path) -> Option<Compaction> {
    let file = std::fs::File::open(path).ok()?;
    let mut last = None;
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        if line.contains("\"isCompactSummary\":true") {
            last = Some(line);
        }
    }
    let v: Value = serde_json::from_str(&last?).ok()?;
    let at = v.get("timestamp")?.as_str()?.parse().ok()?;
    let summary = match v.pointer("/message/content")? {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    };
    (!summary.trim().is_empty()).then_some(Compaction { at, summary })
}

/// Drop everything before the compaction and open with its summary.
pub fn start_at(common: &mut Transcript<Common>, c: Compaction) {
    let first = common.body.iter().position(|m| m.timestamp >= c.at).unwrap_or(common.body.len());
    // Keep a tool call and its result together across the cut.
    let first = (0..first)
        .rev()
        .take_while(|&j| common.body[j].role == Role::Assistant && has_open_call(&common.body[j..first]))
        .last()
        .unwrap_or(first);
    common.body.drain(..first);
    common.body.insert(
        0,
        Message {
            role: Role::User,
            content: vec![Block::Text {
                text: format!(
                    "[Moved here with msess. The earlier part of this conversation was \
                     compacted by the previous agent; its summary follows.]\n\n{}",
                    c.summary
                ),
            }],
            timestamp: c.at,
            model: None,
            stop_reason: None,
            usage: None,
        },
    );
}

/// Whether `messages` starts with a tool call whose result comes later.
fn has_open_call(messages: &[Message]) -> bool {
    messages.first().is_some_and(|m| m.content.iter().any(|b| matches!(b, Block::ToolUse { .. })))
}

/// Apply the output, image and tool-note options.
pub fn apply(common: &mut Transcript<Common>, options: &FitOptions) {
    let mut results = 0;
    let mut images = 0;
    for message in common.body.iter_mut().rev() {
        for block in message.content.iter_mut().rev() {
            match block {
                Block::ToolResult { content, .. } => {
                    results += 1;
                    let recent = options.recent_results.is_none_or(|n| results <= n);
                    let keep = if recent { options.recent_chars } else { options.older_chars };
                    if let Some(keep) = keep {
                        shorten_output(content, keep);
                    }
                }
                Block::Image { .. } => {
                    images += 1;
                    if options.images.is_some_and(|n| images > n) {
                        *block = Block::Text { text: "[image omitted when moved with msess]".into() };
                    }
                }
                _ => {}
            }
        }
    }
    if options.tool_notes {
        to_notes(common);
    }
}

fn shorten_output(content: &mut ToolOutput, keep: usize) {
    let text = match content {
        ToolOutput::Text(t) => std::mem::take(t),
        ToolOutput::Json(v) => {
            // Structured output (blocks with images): keep it when small.
            let s = v.to_string();
            if s.len() <= keep {
                return;
            }
            s
        }
    };
    let total = text.chars().count();
    *content = ToolOutput::Text(if total <= keep {
        text
    } else if keep == 0 {
        format!("[{total} characters of output trimmed when moved with msess]")
    } else {
        let head: String = text.chars().take(keep).collect();
        format!("{head}\n… [{} more characters trimmed when moved with msess]", total - keep)
    });
}

/// Replace every tool call and its result with a one-line note in the
/// conversation: `[Bash: cargo build] → error[E0433]: …`. Turns left
/// without content go, and neighbours of the same role merge.
fn to_notes(common: &mut Transcript<Common>) {
    let mut outcome: HashMap<String, String> = HashMap::new();
    for block in common.body.iter().flat_map(|m| &m.content) {
        if let Block::ToolResult { tool_use_id, content, is_error } = block {
            let text = match content {
                ToolOutput::Text(t) => t.clone(),
                ToolOutput::Json(v) => v.to_string(),
            };
            let line = first_line(&text, 160);
            let line = if *is_error { format!("failed: {line}") } else { line };
            outcome.insert(tool_use_id.clone(), line);
        }
    }
    for message in &mut common.body {
        let content = std::mem::take(&mut message.content);
        message.content = content
            .into_iter()
            .filter_map(|b| match b {
                Block::ToolUse { id, tool } => {
                    let (name, input) = tool.to_canonical();
                    let arg = ["command", "file_path", "path", "filePath", "pattern", "url", "query", "description"]
                        .iter()
                        .find_map(|k| input.get(*k).and_then(Value::as_str))
                        .map(|a| first_line(a, 120))
                        .unwrap_or_default();
                    let head = if arg.is_empty() { format!("[{name}]") } else { format!("[{name}: {arg}]") };
                    // Each note ends its line: a writer may join blocks with nothing between.
                    let text = match outcome.get(&id).filter(|o| !o.is_empty()) {
                        Some(o) => format!("{head} → {o}\n"),
                        None => format!("{head}\n"),
                    };
                    Some(Block::Text { text })
                }
                Block::ToolResult { .. } => None,
                other => Some(other),
            })
            .collect();
    }
    common.body.retain(|m| !m.content.is_empty());
    // Merge runs of one role, so the conversation still alternates.
    let mut merged: Vec<Message> = Vec::with_capacity(common.body.len());
    for message in common.body.drain(..) {
        match merged.last_mut() {
            Some(prev) if prev.role == message.role => {
                prev.content.extend(message.content);
                prev.usage = None;
            }
            _ => merged.push(message),
        }
    }
    // One text block per run, a line per note: writers join blocks with
    // nothing between them.
    for message in &mut merged {
        let mut joined: Vec<Block> = Vec::with_capacity(message.content.len());
        for block in std::mem::take(&mut message.content) {
            match (joined.last_mut(), block) {
                (Some(Block::Text { text: prev }), Block::Text { text }) => {
                    if !prev.ends_with('\n') {
                        prev.push('\n');
                    }
                    prev.push_str(&text);
                }
                (_, block) => joined.push(block),
            }
        }
        message.content = joined;
    }
    common.body = merged;
}

fn first_line(text: &str, max: usize) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    if line.chars().count() <= max {
        line.to_string()
    } else {
        format!("{}…", line.chars().take(max).collect::<String>())
    }
}

pub struct Measure {
    pub tokens: u64,
    pub tool_calls: usize,
    pub images: usize,
}

/// A rough token count (four characters a token, a fixed cost an image).
pub fn measure(body: &[Message]) -> Measure {
    let (mut chars, mut tool_calls, mut images) = (0usize, 0usize, 0usize);
    for block in body.iter().flat_map(|m| &m.content) {
        match block {
            Block::Text { text } | Block::Thinking { text, .. } => chars += text.len(),
            Block::ToolUse { tool, .. } => {
                tool_calls += 1;
                let (name, input) = tool.to_canonical();
                chars += name.len() + input.to_string().len();
            }
            Block::ToolResult { content, .. } => {
                chars += match content {
                    ToolOutput::Text(t) => t.len(),
                    ToolOutput::Json(v) => v.to_string().len(),
                };
            }
            Block::Image { .. } => images += 1,
            Block::Artifact { artifact } => chars += artifact.display_text().len(),
        }
    }
    Measure { tokens: (chars / 4) as u64 + images as u64 * IMAGE_TOKENS, tool_calls, images }
}
