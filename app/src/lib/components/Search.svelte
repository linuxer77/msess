<script lang="ts">
  import { Search } from '@lucide/svelte';
  import { tick } from 'svelte';
  import { lib } from '../state.svelte';
  import { api } from '../api';
  import type { ContentHit, SessionSummary } from '../types';
  import { title } from '../format';
  import Mark from './Mark.svelte';

  let query = $state(''), rows = $state<SessionSummary[]>([]), hits = $state<ContentHit[]>([]);
  let metaPending = $state(true), pending = $state(false), index = $state(0);
  const lines = $derived(hits.flatMap(hit => hit.lines.map(line => ({ hit, line }))));
  let input: HTMLInputElement;
  $effect(() => {
    input.focus();
    const pattern = query.trim();
    let stale = false;
    index = 0; rows = []; hits = []; metaPending = true; pending = !!pattern;
    const meta = setTimeout(async () => {
      try {
        const page = await api.listSessions({ text: pattern, limit: 6 });
        if (!stale) rows = page.items;
      } catch (e) { if (!stale) lib.notify(e); }
      finally { if (!stale) metaPending = false; }
    }, pattern ? 120 : 0);
    const body = setTimeout(async () => {
      if (!pattern) return;
      try { const results = await api.searchContent(pattern); if (!stale) hits = results; }
      catch (e) { if (!stale) lib.notify(e); }
      finally { if (!stale) pending = false; }
    }, 300);
    return () => { stale = true; clearTimeout(meta); clearTimeout(body); };
  });
  function open(i: number) {
    const s = rows[i];
    const item = lines[i - rows.length];
    if (s) lib.fromSearch(s.key, null, s);
    else if (item) lib.fromSearch(item.hit.key, item.line.message);
  }
  async function keydown(e: KeyboardEvent) {
    const n = rows.length + lines.length;
    if (e.key === 'Enter') { e.preventDefault(); open(index); }
    if (n && ['ArrowUp', 'ArrowDown'].includes(e.key)) {
      e.preventDefault(); index = (index + (e.key === 'ArrowUp' ? -1 : 1) + n) % n;
      await tick(); document.querySelector('.results .active')?.scrollIntoView({ block: 'nearest' });
    }
  }
</script>

<label><Search size={18}/><input bind:this={input} bind:value={query} placeholder="Search sessions and messages…" onkeydown={keydown}/></label>
<div class="results">
  <h2>{query.trim()?'Sessions':'Recent sessions'}</h2>
  {#each rows as s,i}
    <button class={{active:i===index}} onclick={()=>open(i)}>
      <Mark id={s.agent}/><span class="clip">{title(s.title)}</span><small>{s.project??''}</small>
    </button>
  {:else}<p>{metaPending?'Searching…':'No matching sessions'}</p>{/each}
  {#if query.trim()}
    <h2>Messages</h2>
    {#each lines as {hit,line},i}
      {const chars=$derived(Array.from(line.text))}
      {const n=$derived(rows.length+i)}
      <button class={{active:index===n}} onclick={()=>open(n)}>
        <Mark id={hit.agent}/>
        <span class="clip">{title(hit.title)}
          <code>{#each line.highlights as [start,end],j}{chars.slice(j?line.highlights[j-1][1]:0,start).join('')}<mark>{chars.slice(start,end).join('')}</mark>{/each}{chars.slice(line.highlights.at(-1)?.[1]??0).join('')}</code>
        </span>
        <small>{line.message===null?hit.project:'#'+(line.message+1)}</small>
      </button>
    {:else}<p>{pending?'Searching…':'No matching messages'}</p>{/each}
  {/if}
</div>

<style>
  label{display:flex;gap:12px;align-items:center;margin-right:24px}
  input{font-size:16px;flex:1;outline:none}
  .results{max-height:60vh;overflow:auto;margin:18px -12px -8px;padding:0 4px}
  h2,p{margin:12px}
  button{width:100%;height:auto;padding:10px;gap:10px;text-align:left;justify-content:start}
  .active{background:var(--g3)}
  small{color:var(--g6);margin-left:auto}
  code{display:-webkit-box;line-clamp:3;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden;color:var(--g7);font-size:12px;white-space:normal;overflow-wrap:anywhere;margin-top:4px}
  mark{color:black;background:white}
</style>
