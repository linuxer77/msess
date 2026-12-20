//! `msess` — the command-line face of msess-core. Every command takes
//! `--json` for machine output (used by the editor extension).

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use msess_core::{Library, SessionQuery, TransferMode, TransferRequest, launch};

#[derive(Parser)]
#[command(name = "msess", version, about = "Browse and move AI agent sessions between tools")]
struct Cli {
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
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
        /// Filter by title, project, id, branch, or model.
        #[arg(long, short)]
        filter: Option<String>,
        #[arg(long, default_value_t = 30)]
        limit: usize,
    },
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
        /// Open the new session in a terminal afterwards.
        #[arg(long)]
        open: bool,
    },
    /// Open a session in its own agent, in a new terminal.
    Open { key: String },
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
    let mut lib = Library::scan();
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
        Cmd::List { agent, project, filter, limit } => {
            let page = lib.list(&SessionQuery { agent, project, text: filter, offset: 0, limit });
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
        Cmd::Move { key, to, remove_source, range, open } => {
            let mode = if remove_source { TransferMode::Move } else { TransferMode::Copy };
            let result = lib.transfer(&TransferRequest { key, target: to, mode, range })?;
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
    }
    Ok(())
}
