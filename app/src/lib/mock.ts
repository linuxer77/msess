import type {
  AgentInfo, AnnotationPatch, BlockView, ContentHit, DeleteRequest, DeleteResult, FitOptions, TransferEstimate, MessageItem, ProjectInfo, SessionQuery,
  SessionSummary, Settings, TransferRequest, TransferResult
} from './types';

const agents: AgentInfo[] = [
  ['claude_code', 'Claude Code', true, true],
  ['claude_code:claude2', 'Claude Code · claude2', true, true],
  ['codex', 'Codex', true, true],
  ['opencode', 'OpenCode', true, true],
  ['antigravity', 'Antigravity', true, false],
  ['cursor', 'Cursor', false, true],
  ['grok', 'Grok', false, false]
].map(([id, name, writable, installed], i) => ({
  id: String(id), harness: String(id).split(':')[0], account: String(id).split(':')[1] ?? null,
  name: String(name), writable: !!writable, installed: !!installed,
  primary: i < 5, sessionCount: 0, bytes: 0
}));
const models = ['claude-opus-5-5', 'claude-sonnet-5-5', 'gpt-6.3-astra', 'deepseek-v3.2', 'gemini-3-pro', 'gpt-5.2', 'grok-code-fast-1'];
const projects = [
  ['atlas-api', 'Fix retries for expired tokens', 'feat/retry-logic', 'src/http/client.ts'],
  ['orbit-web', 'Refactor the navigation sidebar', 'main', 'src/ui/Sidebar.tsx'],
  ['dotfiles', 'Fix tmux pane keybindings', 'main', 'tmux.conf'],
  ['relay', 'Debug websocket reconnects', 'fix/reconnect', 'lib/socket.rs'],
  ['atlas-api', 'Optimize database queries', 'perf/queries', 'src/db/users.ts'],
  ['forge-cli', 'Implement --dry-run flag', 'feat/dry-run', 'cmd/root.go'],
  ['notes-app', 'Sync offline edits on reconnect', 'feat/sync', 'src/sync.ts'],
  ['infra', 'Update staging deployment config', 'main', 'deploy/staging.yaml'],
  ['orbit-web', 'Improve mobile layout on settings page', 'fix/settings', 'src/settings.css'],
  ['kernel-lab', 'Trace memory allocation spikes', 'dev', 'src/alloc.rs'],
  ['chroma', 'Generate accessible theme tokens', 'main', 'src/colors.ts'],
  ['signal-kit', 'Test nested subscriptions', 'test/events', 'lib/events.ts'],
  ['docs', 'Document local setup for Linux', 'main', 'guide/setup.md'],
  ['pipeline', 'Backfill missing analytics events', 'fix/backfill', 'jobs/events.py'],
  ['pocket', 'Add full-text search to bookmarks', 'feat/search', 'src/search.rs'],
  ['canvas', 'Batch draw calls for large scenes', 'main', 'src/render.ts'],
  ['workbench', 'Clean up unused modules', 'chore/cleanup', 'src/main.ts']
];
// Per-project fixtures keep the tool summaries, edits and commands consistent.
const changes = [
  ['pnpm test', 'const response = await fetch(url, init);\nreturn response.json();', 'const response = await withRetry(\n  () => fetch(url, init),\n  { attempts: 3, delay: 250 }\n);\nreturn response.json();', 'Extract a retry helper without changing the request signature.'],
  ['npm run check', '<nav>{links}</nav>', '<nav aria-label="Projects">\n  <ProjectLinks items={links} />\n</nav>', 'Move the project list into its own component so the sidebar can own the collapsed state.'],
  ['tmux source-file tmux.conf', 'bind h select-pane -L', 'bind -r h select-pane -L\nbind -r l select-pane -R', 'The current bindings ignore key repeat. Add the repeat flag to both directions.'],
  ['cargo test socket', 'socket.connect().await?;', 'if !socket.is_connected() {\n    socket.connect().await?;\n}', 'Two reconnect paths race after a timeout. Guard the second connection attempt.'],
  ['pnpm test db', 'await db.user.findMany()', 'await db.user.findMany({\n  select: { id: true, name: true }\n})', 'The list query loads every field. Limit it to the two columns the caller reads.'],
  ['go test ./...', 'return deploy(plan)', 'if dryRun { return printPlan(plan) }\nreturn deploy(plan)', 'Print the plan before the first write when dry run is enabled.'],
  ['pnpm test sync', 'push(notes);', 'await mergeRemote();\nawait push(dirtyNotes);', 'Merge the remote state before pushing local edits.'],
  ['kubectl diff -f deploy/staging.yaml', 'replicas: 1', 'replicas: 2\nminReadySeconds: 5', 'A second replica keeps staging available through a rollout.'],
  ['npm run build', 'display: flex;', 'display: grid;\ngrid-template-columns: repeat(auto-fit, minmax(16rem, 1fr));', 'The form overflows below 480 px. Let the columns wrap.'],
  ['cargo test alloc', 'let mut data = Vec::new();', 'let mut data = Vec::with_capacity(len);', 'Preallocate the buffer to remove the resize spikes.'],
  ['pnpm test contrast', 'return gray[4];', 'return dark ? gray[8] : gray[2];', 'Choose a text token based on the background luminance.'],
  ['npm test', 'notify();', 'queueMicrotask(notify);', 'Defer the notification until all nested subscribers are registered.'],
  ['make docs', 'Run make.', 'Install the build tools first.\nThen run make in the repository root.', 'List the prerequisites before the build step.'],
  ['pytest -q', 'for row in events:', 'for row in missing_events(since):', 'Filter out events that already have a receipt.'],
  ['cargo test search', 'query.like(term)', 'query.matches(escape(term))', 'Escape the search term before passing it to the index.'],
  ['pnpm test render', 'draw(node);', 'batch.add(node);\nif (batch.full) batch.flush();', 'Batch adjacent nodes that share a material.'],
  ['npm run check', 'import { main, legacy } from "./app";', 'import { main } from "./app";', 'The legacy entry point has no callers left.']
];
const base = Date.now();
let scannedAt = new Date(base).toISOString();
let settings: Settings = { terminal: '', defaultMode: 'copy' };
let first = true, serial = 120;
type RecordData = { summary: SessionSummary; count: number; start: number; seed: number; };
const sessions: RecordData[] = [];
const iso = (t: number) => new Date(t).toISOString();
function createSummary(i: number, agent: number, time: number): SessionSummary {
  const [project, title, branch] = projects[i % projects.length];
  const id = (Math.imul(i + 5, 2654435761) >>> 0).toString(16).padStart(8, '0') + '-a41e-42de-89c1-37b1ba321c16';
  const key = agents[agent].id + ':' + id;
  const prefix = ['', 'Review', 'Plan', 'Write tests for', 'Revisit', 'Investigate', 'Document', 'Benchmark'][Math.floor(i / 17) % 8];
  return {
    key, agent: agents[agent].id, harness: agents[agent].harness, account: agents[agent].account, id, title: i % 21 === 18 ? null : prefix ? prefix + ' ' + project + ' ' + ['changes', 'migration', 'edge cases', 'startup', 'regressions'][i % 5] : title,
    project, cwd: project === 'dotfiles' ? '/home/alex/.dotfiles' : '/home/alex/dev/' + project,
    gitBranch: i % 10 === 6 ? null : branch, model: models[agent],
    startedAt: iso(time - (20 + i * 17 % 155) * 60000), updatedAt: iso(time),
    location: '/home/alex/.' + agents[agent].id + '/sessions/' + id + '.jsonl', parentId: null,
    // Sizes span bytes to hundreds of MB, like real agent stores; a few
    // OpenCode rows stay unmeasured (null) as they do right after launch.
    size: i === 0 ? 138240 : i === 9 ? 768 * 1024 ** 2 : i === 13 ? 512 * 1024 ** 2 : agents[agent].harness === 'opencode' && i % 9 === 4 ? null : Math.round(((i * 7919) % 1000) ** 2.6 / 3 + 2400 + (i % 5) * 900),
    originalTitle: null,
    pinned: false,
    tags: i !== 0 && i % 11 === 0 ? ['auth', 'backend'] : i % 13 === 5 ? ['perf'] : i === 2 ? ['release'] : [],
    note: i === 9 ? 'Pick up from the failing retry test; Codex has the latest diff.' : null,
  };
}
for (let i = 0; i < 120; i++) {
  const primary =
    [0, 1, 2, 0, 3, 1, 0, 2, 1, 0, 3, 0, 2, 1, 0, 1, 0][i % 17];
  // Index 1 is the second Claude account (claude2); 5/6 are cursor/grok.
  const a = i === 14 || i === 83 ? 5 : i === 23 || i === 99 ? 6 :
    i % 7 === 3 ? 1 : [0, 2, 3, 4][(primary + (i >= 17 && i % 3 === 0 ? 1 : 0)) % 4];
  const minutes = [2, 14, 38, 62, 125, 181, 265, 360, 480, 655, 844, 1110][i] ?? 1450 + (i - 12) * 310;
  sessions.push({
    summary: createSummary(i, a, base - minutes * 60000),
    seed: i, start: 0, count: i === 3 ? 648 : i === 0 ? 20 : 12 * (1 + (i * 7) % 10)
  });
}
function lookup(key: string) {
  const row = sessions.find(r => r.summary.key === key);
  if (!row) throw 'Session no longer exists. Rescan the library.';
  return row;
}
function folders() {
  const map = new Map<string, ProjectInfo>();
  for (const { summary: s } of sessions) {
    if (!s.cwd) continue;
    const folder = map.get(s.cwd) ?? { name: s.project!, path: s.cwd, agents: [] as string[], sessionCount: 0, lastActive: s.updatedAt, bytes: 0 };
    if (!folder.agents.includes(s.agent)) folder.agents.push(s.agent);
    folder.sessionCount++;
    folder.bytes += s.size ?? 0;
    map.set(s.cwd, folder);
  }
  return [...map.values()];
}
const testOutput = Array.from({ length: 80 }, (_, i) => '  PASS  tests/integration/request-' + (i + 1) + '.test.ts  (' + (i + 3) + ' ms)').join('\n') + '\n80 suites passed';
function message(r: RecordData, index: number, full = false): MessageItem {
  const n = r.start + index, cycle = Math.floor(n / 12), slot = n % 12;
  const [, task, , file] = projects[r.seed % 17];
  const [command, old, replacement, plan] = changes[r.seed % projects.length];
  const retry = r.seed % 17 === 0 && cycle === 0;
  const started = Date.parse(r.summary.startedAt);
  const elapsed = Date.parse(r.summary.updatedAt!) - started;
  const user = [0, 6].includes(slot);
  const text = (value: string): BlockView => ({ kind: 'text', text: value, truncated: false });
  const call = (name: string, summary: string, detail: string, edit = false): BlockView => ({
    kind: 'toolCall', id: 'tool-' + n, name, summary, detail, truncated: false,
    edits: edit ? [{ old, new: replacement }] : []
  });
  const result = (value: string, isError = false): BlockView => ({
    kind: 'toolResult', toolUseId: 'tool-' + (n - 1), isError, text: full ? value : value.slice(0, 260), truncated: !full && value.length > 260
  });
  const requests = ['Check the edge cases before we merge.', 'Can you add a regression test for that?', 'Review the patch and simplify it.', 'Run the full suite and summarize any failures.', 'Update the docs with an example.'];
  const blocks = (): BlockView[] => {
    // Three distinct message matches, including the interrupted HTTP task.
    if (r.seed === 0 && n === 0) return [text('Add retry backoff after a token refresh. Cap it at 3 attempts.')];
    if (r.seed === 0 && n === 18) return [text('Respect Retry-After on 429s too.')];
    if (r.seed === 0 && n === 19) return [text("You've hit your usage limit. Resets in 4h 51m.")];
    if (r.seed === 6 && n === 0) return [text('Use retry backoff when edits fail to sync.')];
    if (r.seed === 7 && n === 0) return [text('Set retry backoff for failed deployments.')];
    switch (slot) {
      case 0: return [text(retry ? 'Add retry logic with exponential backoff to our API client. Retry on 5xx errors and network failures, up to 3 attempts.' : cycle ? requests[cycle % 5] + ' Focus on ' + file + ' (pass ' + cycle + ').' : (r.summary.title ?? task) + '. Check the current implementation in ' + file + ' first.')];
      case 1: return [
        { kind: 'thinking', text: cycle === 1 ? '' : 'I should inspect the existing request flow and error handling before changing how failures propagate.', truncated: false, redacted: cycle === 1 },
        text(retry ? 'I’ll start by reading the current client and its tests to see how requests and errors are handled.' : 'I’ll check `' + file + '` and trace the relevant code paths.'),
        call('Read', file, 'Lines 1–160 of ' + file)];
      case 2: return [result(retry ? 'export async function request(url: string, init: RequestInit) {\n  const response = await fetch(url, init);\n  return response.json();\n}' : '// ' + file + '\n' + old)];
      case 3: return [retry ? call('Read', 'src/http/client.test.ts', 'Lines 1–94') : call('mcp__docs__lookup', 'Check ' + r.summary.project + ' references', '{"query":"' + file + '","limit":5}')];
      case 4: return [result(retry ? 'describe("request", () => {\n  it("parses JSON responses", …);\n});' : 'Found 3 matching references.')];
      case 5: return [text(retry ? 'The client calls `fetch` directly in `request()`. I’ll wrap it in a small retry helper and keep the public API unchanged.\n\n**Retry strategy**\n- Retry network errors and HTTP 500–599 responses.\n- Wait 250 ms, then 500 ms between attempts.\n- Return immediately on 4xx responses.' : 'In `' + file + '`: ' + plan)];
      case 6: return [text(retry ? 'Sounds good. Make sure we respect the Retry-After header too.' : 'Go ahead and verify the changes locally.'), ...(r.seed === 1 && cycle === 0 ? [{ kind: 'image' as const, mediaType: 'image/png' }] : [])];
      case 7: return [text(retry ? 'I’ll use `Retry-After` when present and fall back to exponential backoff.' : 'I’ll make the change and run the checks.'), cycle % 3 === 1 ? call('/review', 'Working tree', '/review --uncommitted') : cycle % 3 === 2 ? call('Write', file, 'Write updated configuration to ' + file) : call('Edit', file, plan, true)];
      case 8: return [result('Updated ' + file)];
      case 9: return [call('Bash', command, '$ ' + command)];
      case 10: return [cycle === 1 ? result('Error: fixture timed out after 5000 ms\nExit status 1', true) : result(testOutput)];
      default: return [text(cycle === 1 ? 'One fixture timed out. I’ll check whether it depends on wall-clock time.' : retry ? 'All **80 tests passed**. The new helper handles transient failures.\n\n```ts\nconst delay = retryAfter ?? 250 * 2 ** attempt;\nawait sleep(delay);\n```' : 'Checks passed for `' + file + '`. The changes are ready for review.'), ...(cycle === 2 ? [{ kind: 'artifact' as const, name: 'test-report.json' }] : [])];
    }
  };
  const b = blocks();
  return { index, role: user || b[0].kind === 'toolResult' ? 'user' : 'assistant', timestamp: iso(started + index * elapsed / Math.max(1, r.count - 1)), model: user ? null : r.summary.model, blocks: b };
}
function search(pattern: string, limit: number) {
  const hits: ContentHit[] = [];
  const query = Array.from(pattern.toLowerCase());
  for (const r of sessions) {
    const { key, title, project, agent } = r.summary;
    const hit: ContentHit = { key, title, project, agent, score: 0, lines: [] };
    for (let i = 0; i < r.count && hit.lines.length < 3; i++) {
      for (const block of message(r, i, true).blocks) {
        const value = 'text' in block ? block.text : block.kind === 'toolCall' ? block.summary : '';
        for (const line of value.split('\n')) {
          const lower = line.toLowerCase();
          const exact = lower.indexOf(pattern.toLowerCase());
          if (exact !== -1) {
            const start = Array.from(lower.slice(0, exact)).length;
            hit.lines.push({ message: i, text: line, highlights: [[start, start + query.length]] });
            hit.score += 2;
            break;
          }
          const chars = Array.from(lower);
          let pos = 0;
          const ranges: [number, number][] = [];
          for (const c of query) {
            const j = chars.indexOf(c, pos);
            if (j < 0 || j - pos > 12 && pos > 0) { pos = -1; break; }
            if (ranges.length && j === pos) ranges[ranges.length - 1][1]++;
            else ranges.push([j, j + 1]);
            pos = j + 1;
          }
          if (pos > 0) {
            hit.lines.push({ message: i, text: line, highlights: ranges });
            hit.score += 1 / ranges.length;
            break;
          }
        }
        if (hit.lines.length === 3) break;
      }
    }
    if (hit.lines.length) hits.push(hit);
  }
  return hits.sort((a, b) => b.score - a.score).slice(0, limit);
}
function transfer(req: TransferRequest): TransferResult {
  const r = lookup(req.key);
  const a = agents.findIndex(x => x.id === req.target);
  if (!agents[a]?.writable) throw (agents[a]?.name ?? req.target) + ' is read-only. Choose a writable agent.';
  if (req.target === r.summary.agent) throw 'Choose a different agent.';
  const [start, end] = req.range ?? [0, r.count];
  if (start < 0 || start >= end || end > r.count) throw 'Invalid message range.';
  const summary = { ...createSummary(serial++, a, Date.now()), title: r.summary.title, project: r.summary.project, cwd: r.summary.cwd, gitBranch: r.summary.gitBranch };
  const sourceRemoved = req.mode === 'move';
  if (sourceRemoved) sessions.splice(sessions.indexOf(r), 1);
  sessions.unshift({ summary, count: end - start, start: r.start + start, seed: r.seed });
  scannedAt = iso(Date.now());
  return {
    target: req.target, id: summary.id, key: a >= 2 ? null : summary.key, location: summary.location,
    resumeCommand: [['claude', '--resume'], ['claude', '--resume'], ['codex', 'resume'], ['opencode', '--session'], ['agy', 'resume']][a].concat(summary.id),
    cwd: summary.cwd, sourceRemoved, messagesCarried: end - start
  };
}
function respond(cmd: string, args: Record<string, unknown>) {
  switch (cmd) {
    case 'status': case 'rescan':
      if (cmd === 'rescan') scannedAt = iso(Date.now());
      return { sessions: sessions.length, scannedAt };
    case 'agents': return agents.map(a => {
      const own = sessions.filter(s => s.summary.agent === a.id);
      return { ...a, sessionCount: own.length, bytes: own.reduce((n, s) => n + (s.summary.size ?? 0), 0) };
    });
    case 'projects': return folders();
    case 'tags': {
      const counts = new Map<string, number>();
      for (const { summary } of sessions) for (const t of summary.tags) counts.set(t, (counts.get(t) ?? 0) + 1);
      return [...counts].map(([name, count]) => ({ name, count })).sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
    }
    case 'annotate': {
      const r = lookup(String(args.key)), p = args.patch as AnnotationPatch, s = r.summary;
      if (p.pinned !== undefined) s.pinned = p.pinned;
      if (p.tags) s.tags = [...new Set(p.tags.map(t => t.trim().replace(/^#/, '').replace(/\s+/g, '-').toLowerCase()).filter(Boolean))];
      if (p.note !== undefined) s.note = p.note?.trim() || null;
      if (p.title !== undefined) {
        const own = p.title?.trim() || null, agentTitle = s.originalTitle ?? s.title;
        s.title = own ?? agentTitle; s.originalTitle = own ? agentTitle : null;
      }
      return s;
    }
    case 'target_model':
      return String(args.target).startsWith('opencode') ? { provider: 'opencode', model: 'big-pickle-free', free: true } : null;
    case 'estimate_transfer': {
      const r = lookup(String(args.key)), f = args.fit as FitOptions;
      const [start, end] = (args.range as [number, number] | null) ?? [0, r.count];
      const n = end - start, source = r.count * 1450;
      const fromCut = f.fromCompaction && !args.range ? Math.min(n, 140) : n;
      const calls = Math.round(fromCut * 0.4);
      const kept = f.recentResults === null ? calls : Math.min(calls, f.recentResults);
      const tokens = f.toolNotes ? fromCut * 120 :
        fromCut * 260 + kept * Math.min(f.recentChars ?? 9000, 9000) / 4 + (calls - kept) * Math.min(f.olderChars ?? 9000, 9000) / 4;
      const images = f.images === null ? 3 : Math.min(3, f.images);
      return { tokens: Math.round(Math.min(tokens + images * 1600, source)), sourceTokens: source, messages: f.toolNotes ? Math.round(fromCut / 3) : fromCut, toolCalls: f.toolNotes ? 0 : calls, images } satisfies TransferEstimate;
    }
    case 'delete_sessions': {
      const { keys, force } = args.request as DeleteRequest;
      const result: DeleteResult = { deleted: [], freed: 0, skipped: [] };
      for (const key of keys) {
        const r = sessions.find(x => x.summary.key === key);
        if (!r) { result.skipped.push({ key, reason: 'no longer exists' }); continue; }
        if (!force && Date.now() - Date.parse(r.summary.updatedAt ?? r.summary.startedAt) < 120000) {
          result.skipped.push({ key, reason: 'written to in the last 2 minutes; it may still be open' }); continue;
        }
        sessions.splice(sessions.indexOf(r), 1);
        result.deleted.push(key); result.freed += r.summary.size ?? 0;
      }
      return result;
    }
    case 'list_sessions': {
      const { text, project, agent, tag, pinned, sort = 'recent', offset = 0, limit } = args.query as SessionQuery;
      const needle = text?.toLowerCase();
      const rows = sessions.map(s => s.summary).filter(s => (!project || s.cwd === project) && (!agent || s.agent === agent) &&
        (!tag || s.tags.includes(tag)) && (!pinned || s.pinned) &&
        (!needle || [s.title, s.project, s.gitBranch, s.id, s.model, s.note, ...s.tags].some(v => v?.toLowerCase().includes(needle))));
      const at = (s: SessionSummary) => Date.parse(s.updatedAt ?? s.startedAt);
      const order: Record<string, (a: SessionSummary, b: SessionSummary) => number> = {
        recent: (a, b) => Number(b.pinned) - Number(a.pinned) || at(b) - at(a),
        oldest: (a, b) => at(a) - at(b),
        started: (a, b) => Date.parse(b.startedAt) - Date.parse(a.startedAt),
        size: (a, b) => (b.size ?? -1) - (a.size ?? -1),
        title: (a, b) => (a.title ?? '\uffff').localeCompare(b.title ?? '\uffff'),
      };
      rows.sort(order[sort]);
      return { items: rows.slice(offset, offset + Math.min(500, limit || 100)), offset, total: rows.length };
    }
    case 'session_detail': {
      const r = lookup(String(args.key)), summary = r.summary;
      const file = projects[r.seed % 17][3];
      const indices = Array.from({ length: r.count }, (_, i) => (i + r.start) % 12);
      return {
        summary, messageCount: r.count, promptCount: indices.filter(n => n === 0 || n === 6).length,
        toolCallCount: indices.filter(n => [1, 3, 7, 9].includes(n)).length,
        tokens: { input: r.count * 893, output: r.count * 172, cacheRead: r.count * 612 }, models: [summary.model],
        firstAt: summary.startedAt, lastAt: summary.updatedAt, filesTouched: [file, ...(r.seed % 17 === 0 ? ['src/http/client.test.ts', 'src/http/retry.ts', 'src/http/errors.ts'] : ['README.md', 'Makefile'])]
      };
    }
    case 'session_messages': {
      const r = lookup(String(args.key)), offset = Number(args.offset);
      return { offset, total: r.count, items: Array.from({ length: Math.min(Number(args.limit), r.count - offset) }, (_, i) => message(r, offset + i)) };
    }
    case 'block_full': {
      const b = message(lookup(String(args.key)), Number(args.message), true).blocks[Number(args.block)];
      return 'text' in b ? b.text : b.kind === 'toolCall' ? b.detail : '';
    }
    case 'search_content': return search(String(args.pattern), Number(args.limit));
    case 'transfer': return transfer(args.request as TransferRequest);
    case 'open_session': case 'open_agent_session': {
      const agent = cmd === 'open_session' ? lookup(String(args.key)).summary.agent : args.agent;
      const a = agents.find(x => x.id === agent);
      if (!a?.installed) throw (a?.name ?? agent) + ' CLI is not installed.';
      return settings.terminal || 'kitty';
    }
    case 'get_settings': return settings;
    case 'set_settings': return settings = { ...args.settings as Settings };
    default: throw 'Unknown command: ' + cmd;
  }
}
export async function mockCall<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const slow = first && cmd === 'status';
  if (slow) first = false;
  await new Promise(resolve => setTimeout(resolve, slow ? 900 : 80 + (cmd.length * 37) % 221));
  return respond(cmd, args) as T;
}
