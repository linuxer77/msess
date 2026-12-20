<script lang="ts">
  import { Search, ListFilter, GitBranch, X } from '@lucide/svelte';
  import Mark from './Mark.svelte';
  import { lib, rowHeight } from '../state.svelte';
  import { age, title, modifier } from '../format';
  let height = $state(0), top = $state(0);
  const start = $derived(Math.max(0, Math.floor(top / rowHeight) - 5));
  const end = $derived(Math.min(lib.total, Math.ceil((top + height) / rowHeight) + 5));
  $effect(() => lib.ensure(start, end));
</script>

<section aria-label="Sessions">
  <div class="bar">
    Sessions <span>{lib.total}</span>
    <button title="Search all sessions (/)" onclick={()=>lib.sheet='search'}><Search size={15}/><kbd>{modifier} K</kbd></button>
  </div>
  <label>
    <ListFilter size={16}/>
    <input type="text" placeholder="Filter sessions…" aria-label="Filter sessions" value={lib.filter} oninput={e=>lib.typeFilter(e.currentTarget.value)}/>
    {#if lib.filter}<button class="icon" title="Clear filter" onclick={()=>lib.typeFilter('')}><X size={14}/></button>{/if}
  </label>
  <div id="sessions" role="region" aria-label="Session list" tabindex="-1" bind:clientHeight={height} onscroll={e=>top=e.currentTarget.scrollTop}>
    <div style:height={lib.total*rowHeight+'px'}>
      <div style:transform={'translateY('+start*rowHeight+'px)'}>
        {#each lib.rows.slice(start,end) as row,i (row?.key??i)}
          {#if row}
            <button class={["row",{selected:lib.active?.key===row.key}]} aria-current={lib.active?.key===row.key}
              style:height={rowHeight+'px'} draggable="true" ondragstart={e=>lib.startDrag(e,row)}
              onclick={()=>lib.selectAt(start+i)} title={title(row.title)+' · '+lib.name(row.agent)}>
              <Mark id={row.agent}/>
              <strong class="clip">{title(row.title)}</strong>
              <time>{age(row.updatedAt??row.startedAt,lib.now)}</time>
              <span class="sub"><span class="clip">{row.project??'No project'}</span>
                {#if row.gitBranch}<GitBranch size={12}/><span class="clip">{row.gitBranch}</span>{/if}
              </span>
            </button>
          {:else}<div style:height={rowHeight+'px'}></div>{/if}
        {/each}
      </div>
    </div>
    {#if lib.failed}<button class="outline" onclick={()=>lib.reload()}>Retry loading sessions</button>
    {:else if !lib.total}
      <div class="empty">{lib.loading?'Loading…':lib.filter?'No matching sessions':'No sessions here'}
        {#if !lib.loading}<button class="outline" onclick={()=>lib.filterBy()}>Show all sessions</button>{/if}
      </div>
    {/if}
  </div>
</section>

<style>
  section{display:flex;flex-direction:column;border-right:1px solid var(--g3)}
  .bar{padding:0 16px 0 20px;gap:10px;font-size:16px;font-weight:600;letter-spacing:-.45px}
  .bar span{font:12px var(--mono);color:var(--g6)}
  .bar button{margin-left:auto;color:var(--g7);padding:0 4px}
  label{display:flex;align-items:center;margin:14px 16px;gap:9px;background:var(--g1);border:1px solid var(--g4);border-radius:4px;min-height:34px;padding:0 10px;color:var(--g6)}
  label:focus-within{border-color:var(--g7)}
  label input{flex:1;outline:none}
  label button{margin-right:-7px}
  #sessions{overflow:auto;flex:1;border-top:1px solid var(--g3);overflow-anchor:none}
  #sessions:focus-visible{outline:none}
  .row{width:100%;display:grid;grid-template-columns:18px 1fr auto;grid-template-rows:20px 17px;gap:6px 11px;padding:0 18px;border-radius:0;align-content:center;text-align:left;border-bottom:1px solid var(--g3)}
  strong{font-size:14px;font-weight:530;letter-spacing:-.18px}
  time{color:var(--g6);font:11.5px var(--mono);margin-left:2px}
  .sub{grid-column:2/-1;color:var(--g6);display:flex;align-items:center;gap:5px;font:11.5px var(--mono)}
  .sub span:first-child{color:var(--g7);font:12px var(--sans);margin-right:7px;max-width:55%}
  .row.selected{background:white;color:black}
  .row.selected :is(time,.sub,.sub span){color:#454545}
</style>
