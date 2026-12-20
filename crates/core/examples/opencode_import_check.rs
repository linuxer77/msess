//! Converts real sessions into OpenCode 2.6's import document, imports each
//! into a *standalone* OpenCode with a scratch database (never the live
//! service), and reads it back with the store. Touches no live store.
//! `XDG_DATA_HOME=<scratch> cargo run --release --example opencode_import_check -- <scratch-dir>`
use txcript::harness::opencode::{OpenCode, OpenCodeStore, v2};
use txcript::{Codec, HarnessId, Store, local};

fn main() {
    let scratch = std::path::PathBuf::from(std::env::args().nth(1).expect("scratch dir"));
    let data = std::env::var("XDG_DATA_HOME").expect("set XDG_DATA_HOME to a scratch dir");
    let sessions = local::discover();
    let mut picks = Vec::new();
    for h in [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Antigravity, HarnessId::OpenCode] {
        // A small and the largest-recent session per agent.
        let mut of: Vec<_> = sessions.iter().filter(|s| s.harness == h).take(15).filter_map(|s| s.read().ok()).collect();
        of.sort_by_key(|t| t.body.len());
        if let Some(t) = of.iter().find(|t| t.body.len() >= 20).cloned() { picks.push((h, t)); }
        if let Some(t) = of.last().cloned() { picks.push((h, t)); }
    }
    for (h, mut t) in picks {
        t.meta.id = format!("ses_{}", uuid::Uuid::new_v4().simple());
        let n = t.body.len();
        let native = OpenCode::from_common(&t).expect("from_common");
        let doc = v2::document(&native.body);
        let file = scratch.join(format!("{}.json", t.meta.id));
        std::fs::write(&file, serde_json::to_vec(&doc).unwrap()).unwrap();
        let mut cmd = std::process::Command::new("opencode");
        cmd.args(["session", "import", "--standalone"]);
        if let Some(d) = t.meta.cwd.as_deref().filter(|d| std::path::Path::new(d).is_dir()) {
            cmd.arg("--directory").arg(d);
        }
        let out = cmd.arg(&file).output().expect("run opencode");
        let stdout = String::from_utf8_lossy(&out.stdout);
        let id = stdout.lines().find_map(|l| l.strip_prefix("Imported session: ")).map(str::trim).map(String::from);
        match (out.status.success(), id) {
            (true, Some(id)) => {
                let store = OpenCodeStore::new(std::path::Path::new(&data).join("opencode/opencode.db"));
                match store.load(&id).and_then(|b| OpenCode::to_common(&b)) {
                    Ok(back) => println!("{h:<12} {n:>5} msgs → imported, read back {:>5} msgs\n    before {}\n    after  {}", back.body.len(), census(&t.body), census(&back.body)),
                    Err(e) => println!("{h:<12} {n:>5} msgs → imported, READ FAILED {e}"),
                }
            }
            _ => println!("{h:<12} {n:>5} msgs → IMPORT FAILED: {}", String::from_utf8_lossy(&out.stderr).lines().take(3).collect::<Vec<_>>().join(" | ")),
        }
    }
}

fn census(body: &[txcript::common::Message]) -> String {
    use txcript::common::{Block, Role};
    let (mut prompts, mut text, mut think, mut calls, mut results, mut images, mut chars) = (0, 0, 0, 0, 0, 0, 0usize);
    for m in body {
        for b in &m.content {
            match b {
                Block::Text { text: t } if m.role == Role::User => { prompts += 1; chars += t.len() }
                Block::Text { text: t } => { text += 1; chars += t.len() }
                Block::Thinking { .. } => think += 1,
                Block::ToolUse { .. } => calls += 1,
                Block::ToolResult { .. } => results += 1,
                Block::Image { .. } => images += 1,
                _ => {}
            }
        }
    }
    format!("prompts {prompts} replies {text} thinking {think} calls {calls} results {results} images {images} text-chars {chars}")
}
