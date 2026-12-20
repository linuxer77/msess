<p align="center"><img src="brand/logo.png" alt="msess" width="560"></p>

# msess

Browse every AI coding-agent session on your machine and move one into
another agent, so you can continue there. Your Claude Code session hit its
usage limit? Drag it onto Codex and keep going with the full history.

Everything stays on your machine.

## Install

**Download msess from the [latest release](https://github.com/linuxer77/msess/releases/latest).** That's the recommended way: ready-made installers, no build tools needed.

| Your system | File | How |
|---|---|---|
| Windows 10/11 | `…_x64-setup.exe` (or `.msi`) | Run it. |
| macOS, Apple Silicon | `…_aarch64.dmg` | Open, drag msess into Applications. |
| macOS, Intel | `…_x64.dmg` | Open, drag msess into Applications. |
| Ubuntu / Debian | `…_amd64.deb` | `sudo apt install ./msess_*_amd64.deb` |
| Fedora / openSUSE | `…x86_64.rpm` | `sudo dnf install ./msess-*.x86_64.rpm` |
| Any Linux, no root | `…-linux-x86_64.tar.gz` | Extract, then `./install.sh` (adds the app to your launcher and `msess` to `~/.local/bin`; `./install.sh --uninstall` removes it). |
| Any Linux, portable | `…_amd64.AppImage` | `chmod +x`, then run it. |

### What you need first

- **The agents themselves.** msess reads the sessions they already saved on your machine, and "Open" starts the agent in a terminal, so install whichever of Claude Code, Codex, OpenCode, Antigravity and so on you use. Moving a session *into* OpenCode needs the `opencode` command on your PATH.
- **Windows:** nothing else. The WebView2 runtime ships with Windows 10/11, and the installer adds it if it's missing.
- **macOS:** macOS 10.13 or newer. The app isn't code-signed yet, so the first time, right-click msess in Applications → **Open** → **Open** (or `xattr -dr com.apple.quarantine /Applications/msess.app`).
- **Linux:** the `.deb` and `.rpm` pull in their dependencies. The `.tar.gz` needs WebKitGTK 4.1 installed: `sudo apt install libwebkit2gtk-4.1-0` (Debian/Ubuntu), `sudo dnf install webkit2gtk4.1` (Fedora), `sudo pacman -S webkit2gtk-4.1` (Arch). The AppImage bundles it.

Building from source is only needed for development; see [Build](#build).

## Supported agents

| Agent | Browse and search | Move sessions into it |
|---|---|---|
| Claude Code (any number of accounts) | yes | yes |
| Codex | yes | yes |
| OpenCode | yes | yes |
| Antigravity CLI | yes | yes |
| Cursor CLI | yes | yes |
| Cursor (desktop) | yes | yes |
| Grok CLI | yes | yes |
| pi | yes | yes |
| Campfire | yes | yes |
| fx | yes | yes |
| Cowork | yes | yes |
| Hermes | yes | no |
| Amp | yes | no |

## Layout

```
crates/core   session library, transfers, terminal launching
crates/cli    `msess` command line, `--json` for scripts and the extension
app/          desktop app: Svelte 5 UI, app/src-tauri Tauri v2 shell
vendor/       session-format library, with small local patches (see NOTICE)
```

## Build

For development. To just use msess, [download a release](#install) instead.

Needs Rust 1.96+, Node 20+, and the Tauri prerequisites for your OS
(https://tauri.app/start/prerequisites/; on Linux: webkit2gtk-4.1).

```sh
cd app && npm install
npm run tauri dev       # run the desktop app
npm run tauri build     # installers for this OS
npm run dev             # UI only, in a browser, with mock data

./scripts/install-linux.sh                 # Linux: build and install for your user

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

msess list --sort size               # also: recent (default), oldest, started, title
msess list --tag backend             # or --pinned
msess pin <key>                      # unpin, tag <key> a b, note <key> "text", rename <key> "title"
msess tags                           # tags in use
msess du                             # disk use per agent and project, largest sessions
msess rm <key>...                    # preview; add --yes to move to the trash
msess rm <key>... --yes --permanent  # delete for good
```

## Your own labels: pins, tags, notes, renames

Stored only by msess, in `~/.local/share/msess/annotations.json` (macOS
`~/Library/Application Support/msess`, Windows `%APPDATA%\msess`). Nothing is
written into an agent's files, so renaming a session in msess doesn't rename it
in Claude Code. Moving or copying a session with msess carries its tags, note
and title along (a move also keeps the pin). Unlike the cache, this file is
your data: don't delete it.

## Disk usage and cleanup

A session's size is its file plus what belongs to it: Claude Code's
`<session-id>/` folder (subagent transcripts, saved tool output), Antigravity's
database side files and `brain/<id>/` folder. OpenCode keeps every session in
one database; its size is that session's stored messages, measured in the
background after launch.

Deleting moves those files to the system trash (restorable from your file
manager) unless you choose permanent. Sessions written to in the last two
minutes are skipped unless you insist, since their agent may still have them
open. OpenCode sessions go through OpenCode itself: trashing archives them
(OpenCode's own reversible removal, which frees no space), permanent runs
`opencode session delete`.

## How moving works

The session is parsed into one shared format and written as a new
native session in the target agent's own store (`~/.claude/projects`,
`~/.codex/sessions`, OpenCode via `opencode session import`, the
Antigravity CLI's conversation database), so it appears in that agent's
resume list. The copy gets a fresh id. "Move" also removes the original
(OpenCode archives it). Reasoning, tool calls and results carry over where
the target can represent them; each agent supplies its own system prompt and
tools, and your project files stay where they are.

A moved session is re-read in full by the target on its first request, with
nothing cached, so the move dialog lets you choose how much history to carry,
with a live token estimate:

- **Lean:** the conversation plus a one-line note per tool action
  (`[Bash: cargo build] → error E0433 …`); no tool output or images.
- **Balanced** (default): starts from the source agent's last compaction
  summary (Claude Code keeps already-compacted history in the file); the last
  12 tool results in full, older output cut to 600 characters, the last 2
  images.
- **Full:** everything verbatim.
- **Customize:** set each of those numbers yourself.

On a long real session these came to about 19k, 67k and 665k tokens. Free-tier models (such as OpenCode's `…-free` models) refuse requests that
long, and the agent resends the whole history with every message, so when
OpenCode's current model is a free one the dialog picks Lean and warns above
about 25k tokens (the CLI prints the same warning). The
model's private reasoning never moves between agents: providers sign or
encrypt it, and the target would reject it. CLI: `msess move <key> --to codex
--preset lean|balanced|full [--results N] [--images N] [--dry-run]`.

## Memory

The UI never holds a transcript: listing reads metadata only, sessions are
parsed on demand with at most three cached, messages arrive in pages of 100
with long blocks truncated, and full-text search reads one session at a time.

## Speed: what msess keeps on disk

Everything lives in `~/.cache/msess` (macOS `~/Library/Caches/msess`,
Windows `%LOCALAPPDATA%\msess`) and can be deleted at any time.

- `sessions.json`: the session list from the last scan, with a change marker
  per session (file mtime and size, plus a SQLite `-wal` beside it). The app
  shows it at once on launch, then re-reads only sessions whose marker moved.
  The same check runs when the window regains focus (about 20 ms when nothing
  changed). OpenCode keeps every session in one database and is re-listed with
  one query.
- `search/`: each session's searchable text (no tool output), zstd-compressed,
  about 16 MB for 750 sessions. Content search reads these instead of parsing
  every transcript: about a quarter second instead of ten. Built in the
  background after the first launch.
- `titles.json`: titles derived from first prompts for untitled sessions.

**Rescan** (`R` in the app, `msess --rescan` on the CLI) forgets all of it and
reads every session again: use it if the list ever looks wrong. A new msess
version discards old caches by itself.
