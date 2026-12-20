//! Turning the library's canonical blocks into small, display-ready views.

use txcript::common::{Block, Tool, ToolOutput};

use crate::model::{BlockView, EditView};

pub const TEXT_LIMIT: usize = 12_000;
pub const DETAIL_LIMIT: usize = 4_000;
pub const RESULT_LIMIT: usize = 4_000;
const EDIT_LIMIT: usize = 3_000;
const MAX_EDITS: usize = 20;

/// Cut `s` to at most `limit` chars on a char boundary.
pub fn clip(s: &str, limit: usize) -> (String, bool) {
    match s.char_indices().nth(limit) {
        Some((at, _)) => (s[..at].to_string(), true),
        None => (s.to_string(), false),
    }
}

pub fn block(b: &Block) -> BlockView {
    match b {
        Block::Text { text } => {
            let (text, truncated) = clip(text, TEXT_LIMIT);
            BlockView::Text { text, truncated }
        }
        Block::Thinking { text, signature, encrypted } => {
            let (text, truncated) = clip(text, TEXT_LIMIT);
            let redacted = text.trim().is_empty() && (signature.is_some() || encrypted.is_some());
            BlockView::Thinking { text, truncated, redacted }
        }
        Block::ToolUse { id, tool } => {
            let (name, summary) = tool_label(tool);
            let full = tool_detail(tool);
            let (detail, truncated) = clip(&full, DETAIL_LIMIT);
            BlockView::ToolCall { id: id.clone(), name, summary, detail, truncated, edits: tool_edits(tool) }
        }
        Block::ToolResult { tool_use_id, content, is_error } => {
            let full = output_text(content);
            let (text, truncated) = clip(&full, RESULT_LIMIT);
            BlockView::ToolResult { tool_use_id: tool_use_id.clone(), text, is_error: *is_error, truncated }
        }
        Block::Image { source } => BlockView::Image { media_type: source.media_type.clone() },
        Block::Artifact { artifact } => BlockView::Artifact { name: artifact.name.clone() },
    }
}

/// The untruncated text behind a block, for "show more".
pub fn block_full(b: &Block) -> String {
    match b {
        Block::Text { text } | Block::Thinking { text, .. } => text.clone(),
        Block::ToolUse { tool, .. } => tool_detail(tool),
        Block::ToolResult { content, .. } => output_text(content),
        Block::Image { source } => source.media_type.clone(),
        Block::Artifact { artifact } => artifact.name.clone(),
    }
}

pub fn output_text(o: &ToolOutput) -> String {
    match o {
        ToolOutput::Text(t) => t.clone(),
        ToolOutput::Json(v) => serde_json::to_string_pretty(v).unwrap_or_default(),
    }
}

fn first_line(s: &str) -> String {
    let line = s.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    clip(line, 140).0
}

pub fn tool_label(tool: &Tool) -> (String, String) {
    match tool {
        Tool::Command { command, args } => {
            (command.clone(), args.as_deref().map(first_line).unwrap_or_default())
        }
        Tool::Read { file_path, .. } => ("Read".into(), file_path.clone()),
        Tool::Write { file_path, content } => {
            ("Write".into(), format!("{file_path} · {} lines", content.lines().count()))
        }
        Tool::Edit { file_path, .. } => ("Edit".into(), file_path.clone()),
        Tool::MultiEdit { file_path, edits } => {
            ("Edit".into(), format!("{file_path} · {} edits", edits.len()))
        }
        Tool::Bash { command, description, .. } => (
            "Bash".into(),
            description.as_deref().map_or_else(|| first_line(command), first_line),
        ),
        Tool::Raw { tool_name, input } => (tool_name.clone(), raw_summary(input)),
    }
}

/// The most telling string argument of an unmodeled tool call.
fn raw_summary(input: &serde_json::Value) -> String {
    const KEYS: &[&str] = &[
        "description", "file_path", "path", "filePath", "command", "cmd", "pattern", "query", "url",
        "prompt",
    ];
    let Some(obj) = input.as_object() else {
        return input.as_str().map(first_line).unwrap_or_default();
    };
    for key in KEYS {
        if let Some(v) = obj.get(*key) {
            if let Some(s) = v.as_str() {
                return first_line(s);
            }
            if let Some(arr) = v.as_array() {
                let joined: Vec<&str> = arr.iter().filter_map(|x| x.as_str()).collect();
                if !joined.is_empty() {
                    return first_line(&joined.join(" "));
                }
            }
        }
    }
    obj.values().find_map(|v| v.as_str().map(first_line)).unwrap_or_default()
}

fn tool_detail(tool: &Tool) -> String {
    match tool {
        Tool::Command { command, args } => match args {
            Some(a) => format!("{command} {a}"),
            None => command.clone(),
        },
        Tool::Read { file_path, offset, limit } => {
            let mut s = file_path.clone();
            if let Some(o) = offset {
                s.push_str(&format!("  from line {o}"));
            }
            if let Some(l) = limit {
                s.push_str(&format!("  ({l} lines)"));
            }
            s
        }
        Tool::Write { content, .. } => content.clone(),
        Tool::Edit { file_path, .. } | Tool::MultiEdit { file_path, .. } => file_path.clone(),
        Tool::Bash { command, workdir, .. } => match workdir {
            Some(w) => format!("$ {command}\n# in {w}"),
            None => format!("$ {command}"),
        },
        Tool::Raw { input, .. } => serde_json::to_string_pretty(input).unwrap_or_default(),
    }
}

fn tool_edits(tool: &Tool) -> Vec<EditView> {
    let edit = |old: &str, new: &str| EditView { old: clip(old, EDIT_LIMIT).0, new: clip(new, EDIT_LIMIT).0 };
    match tool {
        Tool::Edit { old_string, new_string, .. } => vec![edit(old_string, new_string)],
        Tool::MultiEdit { edits, .. } => {
            edits.iter().take(MAX_EDITS).map(|e| edit(&e.old_string, &e.new_string)).collect()
        }
        _ => Vec::new(),
    }
}

/// The file a tool call read or changed, if any.
pub fn touched_file(tool: &Tool) -> Option<&str> {
    match tool {
        Tool::Read { file_path, .. }
        | Tool::Write { file_path, .. }
        | Tool::Edit { file_path, .. }
        | Tool::MultiEdit { file_path, .. } => Some(file_path),
        _ => None,
    }
}
