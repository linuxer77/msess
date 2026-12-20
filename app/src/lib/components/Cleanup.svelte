<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { SvelteMap } from 'svelte/reactivity';
  import { ArrowLeft, ChevronLeft, ChevronRight, Folder, Pin, Trash2, X } from '@lucide/svelte';
  import { errorMessage } from '../api';
  import { bytes, day, time, title } from '../format';
  import { lib, listPage, type Removal } from '../state.svelte';
  import type { SessionSummary, SortKey } from '../types';
  import Mark from './Mark.svelte';
  import Sort from './Sort.svelte';

  const limit = 25;
  const agents = $derived([...lib.agents].sort((a,b)=>b.bytes-a.bytes));
  const projects = $derived([...lib.projects].sort((a,b)=>b.bytes-a.bytes));
  const selected = new SvelteMap<string, Removal>();
  const selection = $derived([...selected.values()]);
  const measured = $derived(selection.reduce((sum,r)=>sum+(r.size??0),0));
  const pending = $derived(selection.filter(r=>r.size===null).length);
  let agent = $state(''), project = $state(''), sort = $state<SortKey>('size');
  let offset = $state(0), total = $state(0), loading = $state(true), error = $state(''), retry = $state(0);
  let rows = $state.raw<SessionSummary[]>([]);
  let list: HTMLDivElement;
  const checked = $derived(rows.filter(r=>selected.has(r.key)).length);
  const filter = $derived(agent ? lib.name(agent) : projects.find(p=>p.path===project)?.name);
  const started = $derived(sort==='started');

  onMount(() => {
    document.getElementById('back')?.focus();
    return () => { tick().then(()=>document.querySelector<HTMLButtonElement>('.cleanup')?.focus()); };
  });
  $effect(() => {
    // A library refresh also changes aggregate sizes and may remove the filter.
    if ((agent && !agents.some(a=>a.id===agent)) || (project && !projects.some(p=>p.path===project))) scope();
  });
  $effect(() => {
    // Track both automatic refreshes and explicit retry requests.
    if (!lib.status) return;
    retry;
    const query = { agent: agent||null, project: project||null, sort, offset, limit };
    let stale = false;
    loading = true; error = '';
    listPage(query).then(page=>{
      if (stale) return;
      if (!page.items.length && offset) {
        offset = Math.floor(Math.max(0,page.total-1)/limit)*limit;
        return;
      }
      total = page.total; rows = page.items;
      for (const row of rows) if (selected.has(row.key)) toggle(row,true);
    }).catch(e=>{if(!stale)error=errorMessage(e)})
      .finally(()=>{if(!stale)loading=false});
    return ()=>{stale=true};
  });
  function pageAt(n: number) {
    offset = n;
    list.scrollTop = 0;
  }
  function scope(id='', path='') {
    agent = id; project = path;
    selected.clear();
    pageAt(0);
  }
  function toggle({key,id,agent,harness,title,size}: SessionSummary, on: boolean) {
    if (on) selected.set(key,{key,id,agent,harness,title,size});
    else selected.delete(key);
  }
  function remove() {
    lib.confirmDelete(selection, keys=>{for(const key of keys)selected.delete(key)});
  }
  function keydown(e: KeyboardEvent) {
    if (!lib.cleanup || lib.sheet || e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || e.target instanceof HTMLSelectElement) return;
    if (e.key==='Delete' && !e.repeat) { e.preventDefault(); remove(); }
  }
</script>

<svelte:window onkeydown={keydown}/>
<div class="storage">
  <aside>
    <div class="bar"><button id="back" onclick={()=>lib.cleanup=false}><ArrowLeft size={16}/>Back to library</button></div>
    <nav aria-label="Disk usage">
      <h2>Disk usage</h2>
      <strong>{bytes(lib.usage)}</strong>
      <p>{lib.status?.sessions} sessions · Measured sizes only</p>
      <h2>Agents</h2>
      {#each agents as a (a.id)}
        <button class={["usage",{current:agent===a.id}]} title={a.name} onclick={()=>scope(agent===a.id?'':a.id)}>
          <Mark id={a.id}/><span class="clip">{a.name}</span>
          <code>{bytes(a.bytes)}</code>
          <i style:width={(lib.usage?100*a.bytes/lib.usage:0)+'%'}></i>
        </button>
      {:else}<p>No agents</p>{/each}
      <h2>Largest projects</h2>
      {#each projects as p (p.path)}
        <button class={["usage",{current:project===p.path}]} title={p.path} onclick={()=>scope('',project===p.path?'':p.path)}>
          <Folder size={15}/><span class="clip">{p.name}</span>
          <code>{bytes(p.bytes)}</code>
          <i style:width={(lib.usage?100*p.bytes/lib.usage:0)+'%'}></i>
        </button>
      {:else}<p>No projects</p>{/each}
    </nav>
  </aside>
  <main>
    <div class="bar">
      <h1>Cleanup</h1>
      {#if filter}<button class="filter" title="Clear filter" onclick={()=>scope()}><span class="clip">{filter}</span><X size={14}/></button>{/if}
      <Sort value={sort} change={value=>{sort=value;pageAt(0)}}/>
    </div>
    <div class="line columns">
      <input type="checkbox" aria-label="Select this page" title="Select this page" disabled={loading||!rows.length||!!error}
        checked={checked>0&&checked===rows.length} indeterminate={checked>0&&checked<rows.length}
        onchange={e=>{for(const row of rows)toggle(row,e.currentTarget.checked)}}/>
      <span>Session</span><span class="project">Project</span><span>{started?'Started':'Last active'}</span><span>Size</span>
    </div>
    <div class="list" bind:this={list} aria-busy={loading}>
      {#if error}
        <div class="empty"><span class="error">{error}</span><button class="outline" onclick={()=>retry++}>Retry</button></div>
      {:else}
        {#each rows as row (row.key)}
          {const date=$derived(started?row.startedAt:row.updatedAt??row.startedAt)}
          <label class={["line",{checked:selected.has(row.key)}]} title={title(row.title)+' · '+lib.name(row.agent)+' · '+(row.cwd??'No project')}>
            <input type="checkbox" disabled={loading} checked={selected.has(row.key)} onchange={e=>toggle(row,e.currentTarget.checked)}/>
            <span class="name"><Mark id={row.agent}/><span class="clip">{title(row.title)}</span>{#if row.pinned}<Pin size={12} fill="currentColor" aria-label="Pinned"/>{/if}</span>
            <span class="project clip">{row.project??'—'}</span>
            <time title={new Date(date).toLocaleString()}>{day(date)} <span>{time(date)}</span></time>
            <code class={{pending:row.size===null}}>{bytes(row.size)}</code>
          </label>
        {:else}<div class="empty">{loading?'Loading…':'No sessions here'}</div>{/each}
      {/if}
    </div>
    <footer>
      {#if selected.size}
        <span>{selected.size} selected · {pending===selected.size?'Pending':bytes(measured)+(pending?' + '+pending+' pending':'')}</span>
        <button class="icon" title="Clear selection" onclick={()=>selected.clear()}><X size={15}/></button>
        <button id="delete-selected" class="outline" disabled={lib.saving} onclick={remove}><Trash2 size={15}/>Delete…</button>
      {:else}<span>Select sessions to delete</span>{/if}
      <div class="pager">
        {total?offset+1:0}–{Math.min(total,offset+limit)} of {total}
        <button class="icon" title="Previous page" disabled={loading||!offset} onclick={()=>pageAt(offset-limit)}><ChevronLeft size={16}/></button>
        <button class="icon" title="Next page" disabled={loading||offset+limit>=total} onclick={()=>pageAt(offset+limit)}><ChevronRight size={16}/></button>
      </div>
    </footer>
  </main>
</div>

<style>
  .storage{position:absolute;inset:0;background:black;display:grid;grid-template-columns:clamp(244px,24vw,340px) minmax(0,1fr);grid-template-rows:minmax(0,1fr);z-index:3}
  aside,main{display:flex;flex-direction:column;min-width:0}
  aside{background:var(--g1);border-right:1px solid var(--g3)}
  aside .bar{padding:0 12px}
  nav,.list{flex:1;overflow:auto;overflow-anchor:none}
  nav{padding:0 12px 20px}
  nav strong{font-size:26px;letter-spacing:-.9px;font-weight:590;margin-left:10px}
  nav p{font-size:12px;color:var(--g6);margin:4px 10px 20px}
  h2{margin:22px 10px 9px}
  .usage{width:100%;height:38px;position:relative;gap:9px;font-weight:430}
  .usage.current,.filter{background:var(--g3)}
  code{font-size:12px}
  .usage code{margin-left:auto;color:var(--g7)}
  .usage i{position:absolute;left:10px;bottom:1px;background:var(--g6);height:2px;max-width:calc(100% - 20px)}
  main{container-type:inline-size}
  main .bar,footer,.line{padding:0 24px;gap:16px}
  h1{font-size:16px;margin:0 auto 0 0}
  .filter{max-width:40%}
  .line{display:grid;align-items:center;grid-template-columns:14px minmax(0,1fr) minmax(90px,18%) 150px 74px;height:46px;border-bottom:1px solid var(--g3)}
  .line > :last-child{text-align:right}
  .columns{font:11px var(--mono);letter-spacing:1px;color:var(--g6);text-transform:uppercase;height:42px;flex:none}
  label{cursor:pointer}
  label:hover{background:var(--g1)}
  .checked,.checked:hover{background:var(--g2)}
  .name,.pager,footer{display:flex;align-items:center}
  .name{gap:10px;font-size:14px;font-weight:530;min-width:0;letter-spacing:-.18px}
  time,.pending,.project,footer{color:var(--g7)}
  time,.pager{font:12px var(--mono);white-space:nowrap}
  footer{border-top:1px solid var(--g3);min-height:56px;gap:7px;flex-wrap:wrap;padding-block:8px}
  .pager{margin-left:auto;gap:5px}
  #delete-selected{color:var(--red)}
  @container(max-width:760px){
    .line{grid-template-columns:14px minmax(0,1fr) 90px 65px}
    main .bar,footer,.line{padding-inline:14px;gap:9px}
    .project,time span{display:none}
    time{font-size:11px}
  }
</style>
