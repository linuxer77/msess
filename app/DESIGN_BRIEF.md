# msess — frontend design brief

You are designing and building the entire frontend of **msess**, a desktop app
(Tauri v2 + Svelte 5 + TypeScript) that lists every local AI coding-agent
session on the machine — Claude Code, Codex, OpenCode, Antigravity, and others —
lets you read them, and lets you **move a session from one agent into another**
so you can continue it there (e.g. Claude hit its usage limit → drag the session
onto Codex → it opens in Codex with the whole history).

The user is a developer who lives in the terminal and uses all of these agents
daily. This is a power tool, used many times a day, often in a hurry. It must
feel like a precise instrument, not a website.

## Hard constraints

- Work only inside this `app/` directory. Do **not** touch `src-tauri/`.
- **Do not change** the exported signatures in `src/lib/api.ts` or the types in
  `src/lib/types.ts` — they mirror the Rust backend exactly. Add helpers in other
  files. If the UI truly needs a backend change, write it in `app/NEEDS.md`.
- No network: use only installed packages —
  `svelte@5`, `@tauri-apps/api@2`, `@lucide/svelte` (icons),
  `@fontsource-variable/geist`, `@fontsource-variable/geist-mono`,
  `@fontsource/instrument-serif`, `@fontsource/ibm-plex-mono`,
  `@fontsource-variable/jetbrains-mono`. Pick fonts deliberately and import only
  the ones you use. No CSS frameworks, no component libraries. If you need
  another package, list it in `app/NEEDS.md` and work without it.
- Svelte 5 runes only (`$state`, `$derived`, `$effect`, `$props`), TS strict.
  Components in `src/lib/components/`, shared state in `src/lib/state.svelte.ts`.
- Must pass `npm run check` and `npm run build` with zero errors before you stop.
- **Write `src/lib/mock.ts`** exporting `mockCall<T>(cmd: string, args: Record<string, unknown>): Promise<T>`
  that serves every command `api.ts` uses, with realistic, varied, deterministic
  data: ~120 sessions across claude_code / codex / opencode / antigravity (+ a
  couple of cursor, grok), ~15 projects with real-looking paths, some untitled
  sessions, one session with 600+ messages, tool calls of every kind (Read,
  Edit with multi-line diffs, Bash with long output, mcp__ tools, /commands),
  thinking blocks (one redacted), tool errors, truncated blocks. Simulate
  latency (80–300 ms), a 900 ms first `status()`, and make `transfer` succeed
  for writable targets and fail with a readable error for read-only ones. The
  app must be fully usable via `npm run dev` in a plain browser.

## Security (non-negotiable)

Session content is **untrusted** (it contains whatever tools printed, web
pages, etc.). Never inject it as HTML. If you render markdown for assistant
text, write a small renderer that HTML-escapes everything first and only emits
a fixed whitelist (paragraphs, headings, lists, bold/italic, inline code, fenced
code blocks, links as plain non-clickable text or `href` restricted to
http/https). No `{@html}` on anything that wasn't escaped by that renderer.

## Memory / performance (the app must stay light as it grows)

- Never hold whole transcripts in the UI. Load messages in pages of 100 via
  `api.sessionMessages`, append on scroll, and drop them when switching sessions.
- Virtualize the session list (it can hold thousands). Hand-roll a small
  fixed-row-height virtual list. For the message stream, use paging plus
  `content-visibility: auto` with `contain-intrinsic-size` on message blocks.
- Collapsed tool calls/results render only their one-line header until opened.
- Fetch `blockFull` only on explicit "show more".
- No polling. Debounce search input (filter list: 120 ms; content search: 300 ms).
- Keep the DOM shallow; avoid huge shadow stacks, blur filters, and
  backdrop-filter (expensive in WebKitGTK on Linux).

## Visual direction: black & white

The user wants **black background, white type, monochrome**. Make it look like
it was made by a typographer who builds developer tools — think the restraint of
Teenage Engineering, Vercel's old docs, Linear's density, a well-set terminal,
Swiss/International-style grids. Precise, quiet, confident, very legible.

- **Palette:** true black `#000` canvas; a deliberate neutral scale (define ~8
  steps as CSS custom properties, e.g. `--g-1 … --g-8`) for surfaces, hairlines,
  muted text. White `#fff` for primary text and for the single strongest
  emphasis. Hierarchy comes from **type weight, size, spacing, and
  inversion** (white block with black text for selection/primary action), not
  from color. The only non-gray allowed is one desaturated red for destructive
  actions / errors, used sparingly.
- **Agents are distinguished without color:** give each agent a small,
  distinctive monochrome mark (a geometric glyph or 1–2 letter monogram set in
  the mono font — e.g. `CC`, `CX`, `OC`, `AG`), used consistently in the
  sidebar, list rows, and transfer dialog.
- **Type:** one clear sans for UI, one mono for ids/paths/code/commands; an
  editorial serif may appear only in rare, intentional places (e.g. empty
  states, the big session title) if it genuinely improves the design. Use a
  real type scale (e.g. 11/12/13/15/20/28) with tabular numbers for counts and
  timestamps. UI base size 13px; content (messages) 14–15px with comfortable
  line-height and max line length ~78ch.
- **Lines over boxes:** 1px hairlines and alignment to a grid instead of cards
  with shadows. Small radii (0–4px), consistent everywhere.
- **Density:** compact but breathable, like a pro tool. A 4px spacing grid.
- **Motion:** minimal and functional — 120–180 ms ease-out for panel/dialog
  enters, drag feedback, and selection. Respect `prefers-reduced-motion`.

### Do NOT produce "AI slop"

No purple/blue gradients, no gradient text, no glassmorphism, no glows or neon,
no big drop shadows, no emoji as icons, no sparkle/magic-wand "AI" iconography,
no rounded-2xl cards everywhere, no pill badges on everything, no centered
marketing-style hero, no generic dashboard stat cards, no placeholder lorem
ipsum, no meaningless decorative illustrations, no "Welcome back!" copy, no
everything-is-a-button. Every element must earn its place. Copy is terse,
lowercase-friendly, and specific ("12 sessions", "moved to codex", not
"Successfully completed your operation!").

## Layout

Native window chrome is kept. The app fills the window; the page itself never
scrolls; panes scroll independently. Interface chrome is `user-select: none`;
message content is selectable.

1. **Sidebar** (~220 px, resizable is a nice-to-have):
   - *Agents*: All, then the primary four, then any others. Each row: mark,
     name, session count. Agents that aren't installed are dimmed with a small
     "not installed" hint; read-only agents are marked.
   - *Projects*: working directories with session counts, most recent first,
     each showing which agents have sessions there (tiny marks).
   - Every writable agent row is a **drop target**.
   - Footer: rescan button with "scanned 2m ago", settings.
2. **Session list** (~360 px): a filter input at top (filters by title,
   project, id, branch, model via `listSessions({text})`), then a virtualized
   list. Each row: agent mark, title (or first-line fallback "untitled"),
   project name, relative time ("3h", "2d"), branch if present. Selected row
   is inverted (white bg, black text). Rows are **draggable**.
3. **Viewer** (rest):
   - Header: big title, agent mark + name, project path (mono, middle-truncated),
     branch, models, started/last active, and a stat line: messages, prompts,
     tool calls, tokens in/out (tabular, abbreviated like 1.2M). Files touched
     in a collapsible list.
   - Actions: **Open** (resume in its own agent → `openSession`), **Move to…**
     (menu of writable agents), copy session id.
   - Message stream: user prompts are visually distinct from assistant prose
     (e.g. a white left rule and slightly heavier weight, or an inverted label —
     your call, but make the conversation's rhythm scannable). Assistant text
     rendered as safe markdown. Tool calls are compact one-line rows
     (`Edit  src/main.rs`, `$ cargo test`) that expand to show detail; Edit
     calls expand to a monochrome diff (`-`/`+` gutters with subtle gray tints,
     not red/green). Tool results are collapsed under their call by default,
     errors marked. Thinking blocks are collapsed, quiet, italic; redacted ones
     say so. Timestamps on hover or in a narrow gutter.
   - Message selection for ranges: shift-click message indices (or a "select
     range" mode) so the user can move only part of a session.

## The core interaction: moving a session

- **Drag** a session row (or the viewer header) onto an agent in the sidebar.
  While dragging: a compact drag ghost (mark + title); valid targets highlight
  (inverted or outlined); the source agent and read-only agents show as
  invalid. Use native HTML5 drag-and-drop (`draggable`, `dragstart`,
  `dragover`, `drop`) — the Tauri window is configured so it works on all
  platforms.
- **Keyboard/menu equivalent:** `m` or "Move to…" opens the same flow.
- Dropping opens a **transfer sheet** (dialog): `source mark → target mark`,
  session title, what carries over (N messages, or the selected range), a
  Copy / Move segmented choice (Move removes the original; OpenCode archives it
  — say so plainly), warnings (target CLI not installed; very long session).
  Confirm with Enter.
- Result state: "moved to codex · 214 messages", the resume command in mono with
  a copy button, and a primary **Open in terminal** action (`openSession` with
  the returned key, or `openAgentSession(target, id, cwd)` if key is null).
  Errors from the backend are shown verbatim in that sheet.

## Other features

- **Command palette / search** (`⌘K` / `Ctrl+K`, and `/`): top section filters
  sessions by metadata instantly; below, full-text results from
  `searchContent` with highlighted match ranges. Enter opens the session and
  scrolls to the hit's message (load pages until it's present).
- **Keyboard:** `j/k` or arrows move in the list, `Enter` focuses the viewer,
  `o` open, `m` move, `r` rescan, `Esc` closes overlays, `?` shows shortcuts.
  Show `⌘` on macOS and `Ctrl` elsewhere.
- **Settings** (small sheet): terminal (text input with placeholder "auto-detect";
  examples kitty, ghostty, wezterm, iTerm, wt), default transfer mode. Uses
  `getSettings`/`setSettings`.
- **States:** first scan (`status()` pending) — a calm, minimal loading state,
  not a spinner circus; empty agent/project; no search results; backend errors
  as small, dismissible toasts at the bottom.

## Deliverables

- The full UI in `src/` (`App.svelte`, `app.css`, `lib/components/*`,
  `lib/state.svelte.ts`, `lib/mock.ts`, any helpers like `lib/markdown.ts`,
  `lib/format.ts`).
- `npm run check` and `npm run build` pass.
- A short `app/DESIGN_NOTES.md`: the design decisions (palette tokens, type
  scale, agent marks, interaction details) and anything left in `NEEDS.md`.
