//! `msess` — the command-line face of msess-core. Every command takes
//! `--json` for machine output (used by the editor extension).

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use msess_core::{FitOptions, Library, SessionQuery, SortKey, TransferMode, TransferRequest, launch};

#[derive(Parser)]
#[command(name = "msess", version, about = "Browse and move AI agent sessions between tools")]
struct Cli {
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
    /// Re-read every session instead of only those that changed since the
    /// last run (rebuilds the saved list and search cache).
    #[arg(long, global = true)]
    rescan: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Agents with session counts.
    Agents,
    /// Projects (working directories) with sessions.
    Projects,
    /// List sessions, newest activity first.
    List {
        /// Only this agent (claude_code, codex, opencode, antigravity, …).
        #[arg(long)]
        agent: Option<String>,
        /// Only this working directory.
        #[arg(long)]
        project: Option<String>,
        /// Filter by title, project, id, branch, model, tags, or note.
        #[arg(long, short)]
        filter: Option<String>,
        /// Only sessions with this tag.
        #[arg(long)]
        tag: Option<String>,
        /// Only pinned sessions.
        #[arg(long)]
        pinned: bool,
        /// recent (default) | oldest | started | size | title
        #[arg(long, default_value = "recent", value_parser = parse_sort)]
        sort: SortKey,
        #[arg(long, default_value_t = 30)]
        limit: usize,
    },
    /// Disk usage per agent and project, and the largest sessions.
    Du {
        /// How many of the largest sessions to show.
        #[arg(long, default_value_t = 15)]
        top: usize,
    },
    /// Delete sessions (to the system trash unless --permanent). Shows what
    /// would go without --yes.
    Rm {
        keys: Vec<String>,
        #[arg(long)]
        permanent: bool,
        /// Also delete sessions written to in the last 2 minutes.
        #[arg(long)]
        force: bool,
        /// Actually delete.
        #[arg(long, short)]
        yes: bool,
    },
    /// Pin a session (pinned sessions lead the list).
    Pin { key: String },
    Unpin { key: String },
    /// Set a session's tags (replaces them; none clears).
    Tag { key: String, tags: Vec<String> },
    /// Set a session's note (empty clears).
    Note { key: String, text: Option<String> },
    /// Give a session your own title in msess (empty restores the agent's).
    Rename { key: String, title: Option<String> },
    /// Tags in use, with counts.
    Tags,
    /// Show a session's stats and messages.
    Show {
        key: String,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Full-text search across session contents.
    Search {
        pattern: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// How many of the newest sessions to scan.
        #[arg(long, default_value_t = 400)]
        within: usize,
    },
    /// Copy (or move) a session into another agent.
    Move {
        key: String,
        /// Target agent id.
        #[arg(long)]
        to: String,
        /// Remove the original after copying.
        #[arg(long)]
        remove_source: bool,
        /// Only messages START..END.
        #[arg(long, value_parser = parse_range)]
        range: Option<(usize, usize)>,
        /// Carry everything verbatim, including history the source agent had
        /// already compacted and old tool output in full (uses far more of the
        /// target's quota). Same as `--preset full`.
        #[arg(long)]
        full_history: bool,
        /// How much history to carry: lean (conversation plus one-line notes
        /// of what tools did), balanced (default), or full.
        #[arg(long, value_parser = ["lean", "balanced", "full"])]
        preset: Option<String>,
        /// Tool results, counted from the end, kept in full.
        #[arg(long)]
        results: Option<usize>,
        /// Images, counted from the end, that are kept.
        #[arg(long)]
        images: Option<usize>,
        /// Show what the move would carry (tokens, calls, images) and stop.
        #[arg(long)]
        dry_run: bool,
        /// Open the new session in a terminal afterwards.
        #[arg(long)]
        open: bool,
    },
    /// Open a session in its own agent, in a new terminal.
    Open { key: String },
}

fn parse_sort(s: &str) -> Result<SortKey, String> {
    serde_json::from_value(serde_json::Value::String(s.to_string()))
        .map_err(|_| "expected recent, oldest, started, size, or title".to_string())
}

/// 1536 → "1.5 KB".
fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    #[allow(clippy::cast_precision_loss)]
    let mut n = bytes as f64;
    let mut u = 0;
    while n >= 1024.0 && u < UNITS.len() - 1 {
        n /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{bytes} B") } else { format!("{n:.1} {}", UNITS[u]) }
}

fn parse_range(s: &str) -> Result<(usize, usize), String> {
    let (a, b) = s.split_once("..").ok_or("expected START..END")?;
    Ok((a.parse().map_err(|_| "bad start")?, b.parse().map_err(|_| "bad end")?))
}

fn print<T: serde::Serialize>(json: bool, value: &T, text: impl FnOnce(&T)) {
    if json {
        println!("{}", serde_json::to_string_pretty(value).unwrap_or_default());
    } else {
        text(value);
    }
}

/// Above this many tokens a moved session is likely refused by free-tier
/// models (OpenCode's free models answered a 17k-token request and refused
/// a ~100k one).
const FREE_TIER_TOKENS: u64 = 25_000;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("msess: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> msess_core::Result<()> {
    let json = cli.json;
    let mut lib = if cli.rescan {
        let lib = Library::scan();
        lib.clear_caches();
        let _ = lib.save_index();
        lib
    } else {
        Library::open()
    };
    // Untitled sessions get their first prompt as a title (cached on disk).
    if matches!(cli.cmd, Cmd::List { .. } | Cmd::Search { .. }) {
        lib.fill_titles();
    }
    match cli.cmd {
        Cmd::Agents => print(json, &lib.agents(), |agents| {
            for a in agents {
                let flags = format!(
                    "{}{}",
                    if a.installed { "" } else { "  (not installed)" },
                    if a.writable { "" } else { "  (read-only)" }
                );
                println!("{:<22} {:<26} {:>5} sessions{flags}", a.id, a.name, a.session_count);
            }
        }),
        Cmd::Projects => print(json, &lib.projects(), |ps| {
            for p in ps {
                println!("{:>4}  {:<24} {}", p.session_count, p.name, p.path);
            }
        }),
        Cmd::List { agent, project, filter, tag, pinned, sort, limit } => {
            let page = lib.list(&SessionQuery { agent, project, text: filter, tag, pinned, sort, offset: 0, limit });
            print(json, &page, |page| {
                for s in &page.items {
                    println!(
                        "{:<12} {}  {:<20} {}\n             {}",
                        s.agent,
                        s.updated_at.unwrap_or(s.started_at).format("%Y-%m-%d %H:%M"),
                        s.project.as_deref().unwrap_or("-"),
                        s.title.as_deref().unwrap_or("(untitled)"),
                        s.key
                    );
                }
                println!("{} of {}", page.items.len(), page.total);
            });
        }
        Cmd::Show { key, offset, limit } => {
            let detail = lib.detail(&key)?;
            let messages = lib.messages(&key, offset, limit)?;
            if json {
                let v = serde_json::json!({ "detail": detail, "messages": messages });
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else {
                println!(
                    "{} · {} · {} messages, {} prompts, {} tool calls",
                    detail.summary.agent,
                    detail.summary.title.as_deref().unwrap_or("(untitled)"),
                    detail.message_count,
                    detail.prompt_count,
                    detail.tool_call_count
                );
                for m in &messages.items {
                    for b in &m.blocks {
                        let line = match b {
                            msess_core::BlockView::Text { text, .. } => format!("{}: {}", m.role, text),
                            msess_core::BlockView::ToolCall { name, summary, .. } => format!("  → {name} {summary}"),
                            _ => continue,
                        };
                        println!("[{}] {}", m.index, line.lines().next().unwrap_or(""));
                    }
                }
            }
        }
        Cmd::Search { pattern, limit, within } => print(json, &lib.search_content(&pattern, limit, within), |hits| {
            for h in hits {
                println!("{} · {}  ({})", h.agent, h.title.as_deref().unwrap_or("(untitled)"), h.key);
                for l in &h.lines {
                    println!("    {}", l.text);
                }
            }
        }),
        Cmd::Move { key, to, remove_source, range, full_history, preset, results, images, dry_run, open } => {
            let mode = if remove_source { TransferMode::Move } else { TransferMode::Copy };
            let mut fit = match preset.as_deref() {
                Some("lean") => FitOptions::lean(),
                Some("full") => FitOptions::full(),
                _ if full_history => FitOptions::full(),
                _ => FitOptions::default(),
            };
            if results.is_some() {
                fit.recent_results = results;
            }
            if images.is_some() {
                fit.images = images;
            }
            let free = msess_core::agents::target_model(&to).filter(|m| m.free);
            if let Some(m) = &free {
                let e = lib.estimate_transfer(&key, range, &fit)?;
                if e.tokens > FREE_TIER_TOKENS {
                    eprintln!(
                        "warning: {} uses the free model {}/{}. Free tiers refuse requests this long (≈{}k tokens, resent with every message); use --preset lean or pick a paid model in {}.",
                        to, m.provider, m.model, e.tokens / 1000, to
                    );
                }
            }
            if dry_run {
                let e = lib.estimate_transfer(&key, range, &fit)?;
                print(json, &e, |e| {
                    println!(
                        "would carry ≈{}k tokens (whole session ≈{}k): {} messages, {} tool calls, {} images",
                        e.tokens / 1000,
                        e.source_tokens / 1000,
                        e.messages,
                        e.tool_calls,
                        e.images
                    );
                });
                return Ok(());
            }
            let result = lib.transfer(&TransferRequest { key, target: to, mode, range, full_history: false, fit: Some(fit) })?;
            print(json, &result, |r| {
                println!("→ {} session {} ({} messages)", r.target, r.id, r.messages_carried);
                println!("  {}", r.location);
                println!("  resume: {}", launch::shell_line(&r.resume_command));
            });
            if open {
                let (argv, env) = lib.resume_in(&result.target, &result.id)?;
                launch::open_in_terminal(&argv, result.cwd.as_deref(), &env, None)?;
            }
        }
        Cmd::Open { key } => {
            let (argv, cwd, env) = lib.resume_argv(&key)?;
            let term = launch::open_in_terminal(&argv, cwd.as_deref(), &env, None)?;
            if !json {
                println!("opened in {term}");
            }
        }
        Cmd::Du { top } => {
            let sizes = msess_core::storage::opencode_sizes(&lib.unmeasured().iter().map(|(_, id)| id.clone()).collect::<Vec<_>>());
            let by_key: std::collections::HashMap<String, u64> = lib
                .unmeasured()
                .into_iter()
                .filter_map(|(k, id)| Some((k, *sizes.get(&id)?)))
                .collect();
            lib.set_sizes(&by_key);
            let _ = lib.save_index();
            let agents = lib.agents();
            let mut projects = lib.projects();
            projects.sort_by_key(|p| std::cmp::Reverse(p.bytes));
            let largest = lib.list(&SessionQuery { sort: SortKey::Size, limit: top, ..SessionQuery::default() });
            if json {
                let v = serde_json::json!({ "agents": agents, "projects": projects, "largest": largest.items });
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else {
                let total: u64 = agents.iter().map(|a| a.bytes).sum();
                println!("{} across {} sessions\n", human(total), lib.len());
                for a in agents.iter().filter(|a| a.session_count > 0) {
                    println!("{:>10}  {:<26} {:>5} sessions", human(a.bytes), a.name, a.session_count);
                }
                println!("\nLargest projects");
                for p in projects.iter().take(10) {
                    println!("{:>10}  {:<24} {}", human(p.bytes), p.name, p.path);
                }
                println!("\nLargest sessions");
                for s in &largest.items {
                    println!(
                        "{:>10}  {:<22} {}\n            {}",
                        human(s.size.unwrap_or(0)),
                        s.agent,
                        s.title.as_deref().unwrap_or("(untitled)"),
                        s.key
                    );
                }
            }
        }
        Cmd::Rm { keys, permanent, force, yes } => {
            if !yes {
                let mut total = 0;
                for k in &keys {
                    let s = lib.summary(k)?;
                    total += s.size.unwrap_or(0);
                    println!("{:>10}  {:<22} {}", human(s.size.unwrap_or(0)), s.agent, s.title.as_deref().unwrap_or("(untitled)"));
                }
                println!(
                    "\nWould {} {} session(s), {}. Add --yes to do it.",
                    if permanent { "permanently delete" } else { "move to trash" },
                    keys.len(),
                    human(total)
                );
                return Ok(());
            }
            let r = lib.delete(&msess_core::DeleteRequest { keys, permanent, force })?;
            print(json, &r, |r| {
                println!("removed {} session(s), freed {}", r.deleted.len(), human(r.freed));
                for s in &r.skipped {
                    println!("skipped {}: {}", s.key, s.reason);
                }
            });
        }
        Cmd::Pin { key } => annotate(&mut lib, json, &key, msess_core::AnnotationPatch { pinned: Some(true), ..Default::default() })?,
        Cmd::Unpin { key } => annotate(&mut lib, json, &key, msess_core::AnnotationPatch { pinned: Some(false), ..Default::default() })?,
        Cmd::Tag { key, tags } => annotate(&mut lib, json, &key, msess_core::AnnotationPatch { tags: Some(tags), ..Default::default() })?,
        Cmd::Note { key, text } => annotate(&mut lib, json, &key, msess_core::AnnotationPatch { note: Some(text), ..Default::default() })?,
        Cmd::Rename { key, title } => annotate(&mut lib, json, &key, msess_core::AnnotationPatch { title: Some(title), ..Default::default() })?,
        Cmd::Tags => print(json, &lib.tags(), |tags| {
            for t in tags {
                println!("{:>4}  #{}", t.count, t.name);
            }
        }),
    }
    Ok(())
}

fn annotate(lib: &mut Library, json: bool, key: &str, patch: msess_core::AnnotationPatch) -> msess_core::Result<()> {
    let s = lib.annotate(key, &patch)?;
    print(json, &s, |s| {
        let tags: Vec<String> = s.tags.iter().map(|t| format!("#{t}")).collect();
        println!(
            "{}{}  {}",
            if s.pinned { "📌 " } else { "" },
            s.title.as_deref().unwrap_or("(untitled)"),
            tags.join(" ")
        );
        if let Some(n) = &s.note {
            println!("  note: {n}");
        }
    });
    Ok(())
}
