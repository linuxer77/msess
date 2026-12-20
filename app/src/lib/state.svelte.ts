import { tick, flushSync } from 'svelte';
import { api, errorMessage } from './api';
import type { AgentInfo, LibraryStatus, ProjectInfo, SessionSummary, Settings, SessionDetail, MessageItem } from './types';

export const rowHeight = 74;
const pageSize = 100;
type Sheet = 'search' | 'transfer' | 'settings' | 'keys';
class Library {
  status = $state<LibraryStatus>();
  agents = $state<AgentInfo[]>([]);
  projects = $state<ProjectInfo[]>([]);
  settings = $state<Settings>({ terminal: '', defaultMode: 'copy' });
  scanning = $state(false);
  collapsed = $state(typeof window !== 'undefined' && window.innerWidth < 960);
  width = $state(232);
  now = $state(Date.now());
  choosing = $state(false);
  filter = $state('');
  agent = $state('');
  project = $state('');
  rows = $state.raw<(SessionSummary | undefined)[]>([]);
  total = $state(0);
  loading = $state(false);
  failed = $state(false);
  active = $state<SessionSummary>();
  position = $state(-1);
  detail = $state.raw<SessionDetail>();
  messages = $state.raw<MessageItem[]>([]);
  fetching = $state(false);
  transcriptError = $state('');
  jump = $state<number | null>(null);
  anchor = $state<number | null>(null);
  edge = $state<number | null>(null);
  range = $derived.by((): [number, number] | null => {
    if (this.anchor === null) return null;
    const end = this.edge ?? this.anchor;
    return [Math.min(this.anchor, end), Math.max(this.anchor, end) + 1];
  });
  sheet = $state<Sheet>();
  busy = $state(false);
  drag = $state<SessionSummary>();
  source = $state<SessionSummary>();
  target = $state('');
  selection = $state<[number, number] | null>(null);
  notices = $state<{ id: number; text: string; error: boolean; }[]>([]);
  private noticeId = 0;
  // A filter and a transcript can change independently while requests are in flight.
  private queryId = 0;
  private requestId = 0;
  private pending = new Map<number, Promise<void>>();
  private queryText = '';
  private timer?: ReturnType<typeof setTimeout>;

  name(id: string) { return this.agents.find(a => a.id === id)?.name ?? id; }
  notify(value: unknown, error = true) {
    const id = ++this.noticeId;
    this.notices = [...this.notices.slice(-2), { id, text: errorMessage(value), error }];
    setTimeout(() => this.dismiss(id), error ? 8000 : 3200);
  }
  dismiss(id: number) { this.notices = this.notices.filter(n => n.id !== id); }
  async copy(text: string) {
    try { await navigator.clipboard.writeText(text); this.notify('Copied', false); }
    catch (e) { this.notify(e); }
  }
  private scanId = 0;
  async scan(rescan = false, afterTransfer = false) {
    if (this.scanning && !afterTransfer) return;
    const scan = ++this.scanId;
    this.scanning = true;
    try {
      const status = await (rescan ? api.rescan() : api.status());
      const [agents, projects] = await Promise.all([api.agents(), api.projects()]);
      if (scan !== this.scanId) return;
      this.now = Date.now();
      this.agents = agents.sort((a, b) => Number(b.primary) - Number(a.primary));
      this.projects = projects.sort((a, b) => (b.lastActive ?? '').localeCompare(a.lastActive ?? ''));
      this.status = status;
      if (!projects.some(p => p.path === this.project)) this.project = '';
      if (!agents.some(a => a.id === this.agent)) this.agent = '';
      await this.reload(afterTransfer ? undefined : this.active?.key);
    } catch (e) { this.notify(e); }
    finally { if (scan === this.scanId) this.scanning = false; }
  }
  filterBy(agent = '', project = '') {
    if (window.innerWidth < 896) this.collapsed = true;
    this.agent = agent; this.project = project; this.filter = '';
    this.reload();
  }
  typeFilter(value: string) {
    this.filter = value;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.reload(), 120);
  }
  async reload(keep?: string, hit: number | null = null) {
    clearTimeout(this.timer);
    this.queryText = this.filter.trim();
    const previous = this.position;
    const id = ++this.queryId;
    this.pending.clear();
    this.loading = true; this.failed = false;
    this.rows = []; this.total = 0;
    this.position = -1;
    document.getElementById('sessions')?.scrollTo(0, 0);
    if (!keep) this.clearSession();
    await this.page(0);
    if (id !== this.queryId) return;
    if (keep && previous >= pageSize && previous < this.total) {
      await this.page(previous);
      if (id !== this.queryId) return;
    }
    this.loading = false;
    const pos = keep === undefined ? 0 : this.rows.findIndex(r => r?.key === keep);
    if (this.total) {
      this.selectAt(Math.max(0, pos), hit, !!keep);
    }
    else this.clearSession();
  }
  page(index: number) {
    const offset = Math.floor(index / pageSize) * pageSize;
    if (this.pending.has(offset)) return this.pending.get(offset)!;
    const id = this.queryId;
    const task = api.listSessions({ agent: this.agent || null, project: this.project || null, text: this.queryText || null, offset, limit: pageSize })
      .then(page => {
        if (id !== this.queryId) return;
        const rows = this.rows.slice();
        rows.length = page.total;
        page.items.forEach((row, i) => rows[page.offset + i] = row);
        this.rows = rows; this.total = page.total;
      }).catch(e => {
        if (id === this.queryId) { this.failed = true; this.notify(e); }
      }).finally(() => { if (id === this.queryId) this.pending.delete(offset); });
    this.pending.set(offset, task);
    return task;
  }
  private titleTimer: ReturnType<typeof setTimeout> | undefined;
  /** Patch titles of already-loaded rows in place (no reset, no scroll jump). */
  refreshTitles() {
    clearTimeout(this.titleTimer);
    this.titleTimer = setTimeout(async () => {
      if (this.loading) return;
      const id = this.queryId;
      const offsets = new Set<number>();
      this.rows.forEach((r, i) => { if (r) offsets.add(Math.floor(i / pageSize) * pageSize); });
      for (const offset of offsets) {
        try {
          const page = await api.listSessions({ agent: this.agent || null, project: this.project || null, text: this.queryText || null, offset, limit: pageSize });
          if (id !== this.queryId) return;
          const titles = new Map(page.items.map(r => [r.key, r.title]));
          let changed = false;
          const rows = this.rows.map(r => {
            if (!r || !titles.has(r.key) || titles.get(r.key) === r.title) return r;
            changed = true;
            return { ...r, title: titles.get(r.key)! };
          });
          if (changed) this.rows = rows;
          const t = this.active && titles.get(this.active.key);
          if (this.active && t && t !== this.active.title) this.active = { ...this.active, title: t };
        } catch { return; }
      }
    }, 400);
  }
  ensure(start: number, end: number) {
    if (this.failed) return;
    for (let i = Math.floor(start / pageSize) * pageSize; i < end; i += pageSize)
      if (!this.rows[i]) this.page(i);
  }
  async selectAt(index: number, hit: number | null = null, refresh = false) {
    if (index < 0 || index >= this.total) return;
    this.position = index;
    if (!this.rows[index]) await this.page(index);
    if (index !== this.position) return;
    const row = this.rows[index];
    if (!row) return;
    if (refresh || hit !== null || this.active?.key !== row.key) this.select(row, hit);
    await tick();
    const list = document.getElementById('sessions');
    if (list) {
      const y = index * rowHeight;
      if (y < list.scrollTop) list.scrollTop = y;
      if (y + rowHeight > list.scrollTop + list.clientHeight) list.scrollTop = y + rowHeight - list.clientHeight;
    }
  }
  clearSession() {
    this.requestId++;
    this.active = undefined; this.detail = undefined; this.messages = []; this.transcriptError = '';
    this.fetching = false; this.jump = null; this.clearRange();
  }
  async select(row: SessionSummary, hit: number | null = null) {
    this.clearSession();
    this.active = row;
    this.jump = hit;
    const id = this.requestId;
    try {
      const [detail, page] = await Promise.all([api.sessionDetail(row.key), api.sessionMessages(row.key, 0, 100)]);
      if (id !== this.requestId) return;
      this.detail = detail; this.messages = page.items;
    } catch (e) {
      if (id === this.requestId) { this.transcriptError = errorMessage(e); this.notify(e); }
    }
  }
  async more() {
    if (this.fetching || !this.active || !this.detail || this.messages.length >= this.detail.messageCount) return;
    this.fetching = true;
    const id = this.requestId;
    try {
      const page = await api.sessionMessages(this.active.key, this.messages.length, 100);
      if (id !== this.requestId) return;
      if (!page.items.length) throw 'No further messages returned. Try rescanning.';
      this.messages = this.messages.concat(page.items);
    } catch (e) {
      if (id === this.requestId) { this.transcriptError = errorMessage(e); this.notify(e); }
    } finally { if (id === this.requestId) this.fetching = false; }
  }
  async fromSearch(key: string, hit: number | null, row?: SessionSummary) {
    this.close();
    clearTimeout(this.timer);
    const index = this.rows.findIndex(s => s?.key === key);
    const found = row ?? this.rows[index];
    const current = this.requestId;
    try {
      const session = found ?? (await api.sessionDetail(key)).summary;
      if (current !== this.requestId) return;
      if (index < 0) {
        // A global result may be outside the current project or loaded pages.
        this.agent = ''; this.project = ''; this.filter = session.id;
        await this.reload(undefined, hit);
        if (this.filter !== session.id) return;
      } else {
        this.selectAt(index, hit);
      }
      if (this.active?.key !== session.key) this.select(session, hit);
      await tick();
      this.focusViewer();
    } catch (e) { this.notify(e); }
  }
  focusViewer() { document.getElementById('transcript')?.focus(); }
  clearRange() {
    this.anchor = null; this.edge = null; this.choosing = false;
  }
  choose(index: number, shift: boolean) {
    if (this.anchor === null || (!shift && this.edge !== null)) {
      this.anchor = index; this.edge = null;
    } else if (!shift && this.anchor === index) this.anchor = null;
    else this.edge = index;
  }
  transfer(row = this.active, target = '') {
    if (!row || this.sheet) return;
    this.source = row; this.target = target;
    this.selection = this.active?.key === row.key ? this.range : null;
    this.sheet = 'transfer';
  }
  startDrag(event: DragEvent, row: SessionSummary) {
    if (!event.dataTransfer) return;
    event.dataTransfer.setData('text/plain', row.key);
    event.dataTransfer.effectAllowed = 'copyMove';
    flushSync(() => this.drag = row);
    document.querySelector('aside nav')?.scrollTo(0, 0);
    const ghost = document.getElementById('ghost');
    if (ghost) event.dataTransfer.setDragImage(ghost, 12, 14);
  }
  close() { if (!this.busy) this.sheet = undefined; }
  async open(key = this.active?.key) {
    if (!key) return;
    try { this.notify('Opened in ' + await api.openSession(key), false); }
    catch (e) { this.notify(e); }
  }
}
export const lib = new Library();
