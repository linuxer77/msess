# msess design notes

## Reading the library

Black (#000) is the canvas. The eight neutral tokens run from --g1 (#0b0b0b) through --g8 (#e5e5e5). The sidebar and tools use the low end, borders use --g3 and --g4, and secondary text uses --g6 and --g7. White inverts the selected session and primary action. Destructive actions and errors use --red (#df9292).

Geist sets the interface at 13 px, session titles at 14 px, transcript text at 14.5 px and the viewer title at 26 px. Geist Mono sets 11–12 px labels, timestamps, paths and IDs, plus code. Tabular figures keep counts aligned.

The agent marks are a radial burst for Claude Code, a terminal hexagon for Codex, a cut-out square for OpenCode, an arch for Antigravity, a faceted cube for Cursor and a slashed circle for Grok. Other agents use two initials. A lock indicates read-only storage.

## Interaction

The sidebar starts at 232 px on wide windows. Drag its edge to resize, double-click to reset or collapse it to marks. Session rows are virtualized at 74 px. The viewer requests 100 messages at a time and releases the previous session on switch. Tool results fold under their calls. Assistant Markdown escapes the source before applying a fixed set of tags. Links stay plain text.

Click a message number, then Shift-click the other endpoint. The displayed range is inclusive and one-based. The API receives a zero-based, half-open range. Dragging to an agent and pressing M share the same confirmation sheet. Copy keeps the original. Move removes it or archives it in OpenCode.

Ctrl K (⌘ K on Mac) or / searches the whole library. Metadata and content queries wait 120 ms and 300 ms respectively. A hit outside the loaded list narrows the filter to its session ID. Press ? for shortcuts.

## Development

The browser mock starts with 120 sessions across 15 projects. Search for “pass 53” to test a jump to message 637 of 648. Transfers and settings last until reload. Terminal launches are simulated.

TypeScript is pinned to 6.0.3 from the local cache. The supplied TypeScript 7 checker required an unavailable Svelte content mapper. No additional package or backend change is needed. Both npm checks passed, along with offline render and state tests. The sandbox blocked browser execution, so visual layout and native drag behavior still need a live check.
