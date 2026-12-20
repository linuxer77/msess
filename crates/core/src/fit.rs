//! Fitting a session for continuing in another agent.
//!
//! An agent's session file keeps far more than the agent was working from:
//! Claude Code compacts long sessions into a summary but leaves the history
//! before it in the file, and old tool output (file dumps, build logs,
//! screenshots) is most of any long session. Carried verbatim, all of it is
//! re-sent on the first request in the target, uncached. So by default a copy
//! starts at the last compaction summary and keeps old tool output short.

use std::io::{BufRead, BufReader};
use std::path::Path;

use chrono::{DateTime, Utc};
use serde_json::Value;
use txcript::common::{Block, Message, Role, ToolOutput};
use txcript::{Common, Transcript};

/// Tool results counted from the end that keep their output (capped).
const RECENT_RESULTS: usize = 12;
/// Cap on a recent tool result, in characters.
const RECENT_CAP: usize = 24_000;
/// What an older tool result keeps, in characters.
const OLD_KEEP: usize = 600;
/// Images counted from the end that are kept.
const RECENT_IMAGES: usize = 2;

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

/// Shorten old tool output and drop old images; recent ones stay.
pub fn shorten(common: &mut Transcript<Common>) {
    let mut results = 0;
    let mut images = 0;
    for message in common.body.iter_mut().rev() {
        for block in message.content.iter_mut().rev() {
            match block {
                Block::ToolResult { content, .. } => {
                    results += 1;
                    let keep = if results <= RECENT_RESULTS { RECENT_CAP } else { OLD_KEEP };
                    shorten_output(content, keep);
                }
                Block::Image { .. } => {
                    images += 1;
                    if images > RECENT_IMAGES {
                        *block = Block::Text { text: "[image omitted when moved with msess]".into() };
                    }
                }
                _ => {}
            }
        }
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
    *content = ToolOutput::Text(if text.chars().count() <= keep {
        text
    } else {
        let head: String = text.chars().take(keep).collect();
        let total = text.chars().count();
        format!("{head}\n… [{} more characters trimmed when moved with msess]", total - keep)
    });
}
