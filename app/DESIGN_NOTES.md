# msess design notes

## Reading the library

Black (#000) is the canvas. The eight neutral tokens run from --g1 (#0b0b0b) through --g8 (#e5e5e5). The sidebar and tools use the low end, borders use --g3 and --g4, and secondary text uses --g6 and --g7. White inverts the selected session and primary action. Destructive actions and errors use --red (#df9292).

Geist sets the interface at 13 px, session titles at 14 px, transcript text at 14.5 px and the viewer title at 26 px. Geist Mono sets 11–12 px labels, timestamps, paths and IDs, plus code. Tabular figures keep counts aligned.

The agent marks are a radial burst for Claude Code, a terminal hexagon for Codex, a cut-out square for OpenCode, an arch for Antigravity, a faceted cube for Cursor and a slashed circle for Grok. Other agents use two initials. A lock indicates read-only storage.

## Interaction

The sidebar starts at 232 px on wide windows. Drag its edge to resize, double-click to reset or collapse it to marks. Session rows are virtualized at 74 px. The viewer requests 100 messages at a time and releases the previous session on switch. Tool results fold under their calls. Assistant Markdown escapes the source before applying a fixed set of tags. Links stay plain text.

Click a message number, then Shift-click the other endpoint. The displayed range is inclusive and one-based. The API receives a zero-based, half-open range. Dragging to an agent and pressing M share the same confirmation sheet. Copy keeps the original. Move removes it or archives it in OpenCode.

Ctrl K (⌘ K on Mac) or / searches the whole library. Metadata and content queries wait 120 ms and 300 ms respectively. A hit outside the loaded list narrows the filter to its session ID. Press ? for shortcuts.

## Personal organization

The list header names the current order. S focuses its native selector. Recent activity puts pins first. Oldest uses last activity, Newest started uses start time, Largest uses measured bytes and Name uses the displayed title. A sidebar choice replaces the previous scope and clears the text filter. The sort stays in effect across scopes.

A filled pin sits under the agent mark. Hovering or focusing the same spot on another row reveals its pin action. P toggles the selected session. The second line keeps the project and shows the first tag with a count of additional tags, falling back to the branch. A note mark sits beside the title. These cues leave the virtual row height at 74 px.

E or the viewer pencil opens one sheet for title, tags and note. The original title and a two-line note preview sit under the viewer title. Click the note for the complete text. Click a tag to filter the library. The editor suggests existing tags and checks the storage limits before saving. Clearing the title sends null. Only changed fields go to msess, and the agent’s files stay untouched. All annotations render as plain text.

## Disk usage and cleanup

The right edge of each row pairs age with size. Hover or focus an agent or project in the sidebar to see its measured size in place of the count. Cleanup shows the same figures together, ordered by size. The total sums agent bytes once. Projects are another breakdown of the same data. Pending means the session has no measurement yet.

D opens cleanup with the library still mounted behind it. The usage pane filters by agent or project. The table starts with the largest sessions and asks for 25 summaries at a time. Its header checkbox selects just that page. Checked sessions carry across pages and sorts by key, with only the fields needed for review. Changing scope clears the selection. D or Escape returns to the library.

Delete opens the same review sheet for the active session or the checked cleanup rows. Cancel receives focus. Move to Trash is the default. OpenCode archives trashed sessions and frees no space. Permanent deletion requires a separate acknowledgment. Including sessions written to in the last two minutes is always opt-in. The result lists freed bytes and each skipped session with its reason. Skipped rows stay selected in cleanup.

Annotation responses replace the affected summary immediately. If order or membership can change, the list reconciles with the backend. Refreshes keep the visible pages and transcript in place when possible, using the nearest remaining row if the selection disappears.

## Development

The browser mock starts with 120 sessions across 15 projects. Search for “pass 53” to test a jump to message 637 of 648. Transfers, settings, annotations and deletions last until reload. The browser mock counts archived OpenCode bytes in its deletion result. The review sheet discounts those bytes in browser mode. Native results already exclude them. For a session that started with a null title, the mock also returns the rename when the editor sends a null title to restore it. Native storage clears the override independently of the agent title. Terminal launches are simulated.

TypeScript is pinned to 6.0.3 from the local cache. The supplied TypeScript 7 checker required an unavailable Svelte content mapper. No additional package or backend change is needed. Run `npm run check` and `npm run build`. The mock flows were exercised in a DOM harness. The sandbox blocked browser startup, so visual layout and native drag behavior still need a live check.
