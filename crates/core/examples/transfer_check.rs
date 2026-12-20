//! Converts real sessions into other agents' formats under a temp root and
//! reads them back with each agent's own parser. Touches no live store.
//! `cargo run --release --example transfer_check -- <scratch-dir>`
use txcript::harness::{antigravity::AntigravityStore, claude_code::ClaudeStore, codex::CodexStore};
use txcript::{HarnessId, Store, local};

fn main() {
    let scratch = std::path::PathBuf::from(std::env::args().nth(1).expect("scratch dir"));
    let sessions = local::discover();
    // A recent, non-trivial session from each source agent.
    let pick = |h: HarnessId| {
        sessions
            .iter()
            .filter(|s| s.harness == h)
            .filter_map(|s| s.read().ok())
            .find(|t| t.body.len() >= 20)
    };
    let targets = [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Antigravity];
    for source in [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::OpenCode, HarnessId::Antigravity] {
        let Some(mut t) = pick(source) else {
            println!("{source}: no session with 20+ messages");
            continue;
        };
        for target in targets.into_iter().filter(|t| *t != source) {
            t.meta.id = uuid::Uuid::new_v4().to_string();
            let root = scratch.join(format!("{source}-to-{target}"));
            let result = local::write(target, &t, Some(&root)).and_then(|w| {
                let found = match target {
                    HarnessId::ClaudeCode => {
                        let st = ClaudeStore::new(&root);
                        let d = st.discover()?;
                        st.load(&d[0].reference).map(|n| (d.len(), n.meta.id.clone())).map(|x| (x, w))
                    }
                    HarnessId::Codex => {
                        let st = CodexStore::new(&root);
                        let d = st.discover()?;
                        st.load(&d[0].reference).map(|n| (d.len(), n.meta.id.clone())).map(|x| (x, w))
                    }
                    _ => {
                        let st = AntigravityStore::new(&root);
                        let d = st.discover()?;
                        st.load(&d[0].reference).map(|n| (d.len(), n.meta.id.clone())).map(|x| (x, w))
                    }
                };
                found
            });
            match result {
                Ok(((n, id), w)) => println!(
                    "{source:<12} → {target:<12} OK  {} msgs, rediscovered {n}, id {}{}",
                    t.body.len(),
                    &id[..8.min(id.len())],
                    if id == w.id { "" } else { " (id mismatch!)" }
                ),
                Err(e) => println!("{source:<12} → {target:<12} FAIL {e}"),
            }
        }
    }
}
