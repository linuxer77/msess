<script lang="ts">
  import { Search, ListFilter, GitBranch, X, Pin, StickyNote } from '@lucide/svelte';
  import Sort from './Sort.svelte';
  import Mark from './Mark.svelte';
  import { lib, rowHeight } from '../state.svelte';
  import { age, title, modifier, bytes } from '../format';
  let height = $state(0), top = $state(0);
  const start = $derived(Math.max(0, Math.floor(top / rowHeight) - 5));
  const end = $derived(Math.min(lib.total, Math.ceil((top + height) / rowHeight) + 5));
  $effect(() => lib.ensure(start, end));
</script>

<section aria-label="Sessions">
  <div class="bar">
    <Sort value={lib.sort} change={sort=>{lib.sort=sort;lib.reload()}}/>
    <span class="clip" title={lib.total+' sessions'}>{lib.total}</span>
    <button title="Search all sessions (/)" onclick={()=>lib.sheet='search'}><Search size={15}/><kbd>{modifier} K</kbd></button>
  </div>
  <label>
    <ListFilter size={16}/>
    <input type="text" placeholder="Filter sessions, tags, notes…" aria-label="Filter sessions" value={lib.filter} oninput={e=>lib.typeFilter(e.currentTarget.value)}/>
    {#if lib.filter}<button class="icon" title="Clear filter" onclick={()=>lib.typeFilter('')}><X size={14}/></button>{/if}
  </label>
  <div id="sessions" role="region" aria-label="Session list" tabindex="-1" bind:clientHeight={height} onscroll={e=>top=e.currentTarget.scrollTop}>
    <div style:height={lib.total*rowHeight+'px'}>
      <div style:transform={'translateY('+start*rowHeight+'px)'}>
        {#each lib.rows.slice(start,end) as row,i (row?.key??i)}
          {#if row}
            {const date=$derived(lib.sort==='started'?row.startedAt:row.updatedAt??row.startedAt)}
            {const pin=$derived(row.pinned?'Unpin':'Pin')}
            <div class={["entry",{selected:lib.active?.key===row.key}]}>
              <button class="row" aria-current={lib.active?.key===row.key}
                style:height={rowHeight+'px'} draggable="true" ondragstart={e=>lib.startDrag(e,row)}
                onclick={()=>lib.selectAt(start+i)} title={title(row.title)+' · '+lib.name(row.agent)+(row.gitBranch?' · '+row.gitBranch:'')}>
                <Mark id={row.agent}/>
                <strong><span class="clip">{title(row.title)}</span>{#if row.note}<StickyNote size={13} aria-label="Has note"/>{/if}</strong>
                <time title={(lib.sort==='started'?'Started ':'Last active ')+new Date(date).toLocaleString()}>{age(date,lib.now)}</time>
                <span class="sub">
                  <span class="clip project">{row.project??'No project'}</span>
                  {#if row.tags.length}
                    <span class="clip tags" title={row.tags.map(t=>'#'+t).join(' ')}>#{row.tags[0]}</span>
                    {#if row.tags.length>1}<span>+{row.tags.length-1}</span>{/if}
                  {:else if row.gitBranch}<GitBranch size={12}/><span class="clip">{row.gitBranch}</span>{/if}
                </span>
                <span class="size" title={row.size===null?'Measurement pending':row.size.toLocaleString()+' bytes'}>{bytes(row.size)}</span>
              </button>
              <button class="icon pin" aria-label={pin+' '+title(row.title)} aria-pressed={row.pinned}
                title={pin+' session (P)'} disabled={lib.saving} onclick={()=>lib.pin(row)}>
                <Pin size={13} fill={row.pinned?'currentColor':'none'}/>
              </button>
            </div>
          {:else}<div style:height={rowHeight+'px'}></div>{/if}
        {/each}
      </div>
    </div>
    {#if lib.failed}<button class="outline" onclick={()=>lib.reload()}>Retry loading sessions</button>
    {:else if !lib.total}
      <div class="empty">{lib.loading?'Loading…':lib.filter||lib.tag?'No matching sessions':lib.pinned?'No pinned sessions':'No sessions here'}
        {#if !lib.loading}<button class="outline" onclick={()=>lib.filterBy()}>Show all sessions</button>{/if}
      </div>
    {/if}
  </div>
</section>

<style>
  section{container-type:inline-size;display:flex;flex-direction:column;border-right:1px solid var(--g3)}
  .bar{padding:0 16px 0 20px;gap:10px;font-size:16px;font-weight:600;letter-spacing:-.45px}
  .bar span{font:12px var(--mono);color:var(--g6)}
  .bar button{margin-left:auto;color:var(--g7);padding:0 4px}
  label{display:flex;align-items:center;margin:14px 16px;gap:9px;background:var(--g1);border:1px solid var(--g4);border-radius:4px;min-height:34px;padding:0 10px;color:var(--g6)}
  label:focus-within{border-color:var(--g7)}
  label input{flex:1;outline:none}
  label button{margin-right:-7px}
  #sessions{overflow:auto;flex:1;border-top:1px solid var(--g3);overflow-anchor:none}
  #sessions:focus-visible{outline:none}
  @container(max-width:305px){kbd{display:none}.bar{padding:0 12px;gap:7px}}
  .entry{position:relative}
  .pin{position:absolute;top:36px;left:12px;opacity:0;color:var(--g6)}
  .entry:hover .pin,.pin:focus-visible,.pin[aria-pressed=true]{opacity:1}
  .pin[aria-pressed=true]{color:white}
  .selected .pin{color:black}
  .selected .pin:hover{background:#ddd}
  .row{width:100%;display:grid;grid-template-columns:18px minmax(0,1fr) auto;grid-template-rows:20px 17px;gap:6px 11px;padding:0 18px;border-radius:0;align-content:center;text-align:left;border-bottom:1px solid var(--g3)}
  strong{display:flex;min-width:0;align-items:center;gap:6px;font-size:14px;font-weight:530;letter-spacing:-.18px}
  time,.size{justify-self:end;color:var(--g6);font:11.5px var(--mono);margin-left:2px}
  .sub{grid-column:2;min-width:0;color:var(--g6);display:flex;align-items:center;gap:5px;font:11.5px var(--mono)}
  .tags{color:var(--g7)}
  .project{color:var(--g7);font:12px var(--sans);margin-right:3px;flex-shrink:0;max-width:50%}
  .selected .row{background:white;color:black}
  .selected :is(time,.size,.sub,.sub span){color:#454545}
  @container(max-width:305px){
    .row{padding:0 12px;column-gap:7px}
    .pin{left:6px}
    .sub{gap:3px}
    .sub,.size,time{font-size:11px}
  }
</style>
