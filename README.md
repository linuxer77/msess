# msess

Browse every AI coding-agent session on your machine and move one into
another agent, so you can continue there. Your Claude Code session hit its
usage limit? Drag it onto Codex and keep going with the full history.

Works with Claude Code, Codex, OpenCode, and the Antigravity CLI, plus
Cursor, Grok CLI, pi and others that [txcript](https://github.com/skillsynchq/txcript)
supports. Everything stays local.

## Layout

```
crates/core   session library, transfers, terminal launching (on txcript)
crates/cli    `msess` command line, `--json` for scripts and the extension
app/          desktop app: Svelte 5 UI, app/src-tauri Tauri v2 shell
vendor/       txcript, with small local patches (see NOTICE)
```

## Build

Needs Rust 1.96+, Node 20+, and the Tauri prerequisites for your OS
(https://tauri.app/start/prerequisites/; on Linux: webkit2gtk-4.1).

```sh
cd app && npm install
npm run tauri dev       # run the desktop app
npm run tauri build     # installers for this OS
npm run dev             # UI only, in a browser, with mock data

cargo run --release -p msess-cli -- list   # the CLI
```

## CLI

```sh
msess agents                         # agents and session counts
msess list --agent claude_code       # recent sessions (keys on the second line)
msess show <key>                     # stats and messages
msess search "relay bug"             # full-text search
msess move <key> --to codex --open   # copy into Codex and open it
msess move <key> --to opencode --remove-source --range 0..120
```

## How moving works

The session is parsed into txcript's common model and written as a new
native session in the target agent's own store (`~/.claude/projects`,
`~/.codex/sessions`, OpenCode via `opencode session import`, the
Antigravity CLI's conversation database), so it appears in that agent's
resume list. The copy gets a fresh id. "Move" also removes the original
(OpenCode archives it). Reasoning, tool calls and results carry over where
the target can represent them; each agent supplies its own system prompt and
tools, and your project files stay where they are.

## Memory

The UI never holds a transcript: listing reads metadata only, sessions are
parsed on demand with at most three cached, messages arrive in pages of 100
with long blocks truncated, and full-text search parses one session at a time.
