<script lang="ts">
  import { Pin, Pencil, Trash2, Copy, SquareTerminal, ArrowRightLeft, ChevronDown, Folder, GitBranch, Cpu, Clock3, MessagesSquare, Wrench, FileText, ArrowDown, ArrowUp, MessageSquareText } from '@lucide/svelte';
  import { lib } from '../state.svelte';
  import { title, compact, day, time, bytes } from '../format';
  import Mark from './Mark.svelte';
  import Transcript from './Transcript.svelte';
  const s = $derived(lib.active);
  const detail = $derived(lib.detail);
  const model = $derived(detail?.models.join(", ") || s?.model);
  const start = $derived(detail?.firstAt ?? s?.startedAt);
  const end = $derived(detail?.lastAt ?? s?.updatedAt);
  let files = $state(false);
  const key = $derived(s?.key);
  $effect(() => { if (key) files = false; });
</script>

<main>
  {#if s}
    <div class="bar">
      <Mark id={s.agent} size={19}/><strong class="clip" title={lib.name(s.agent)}>{lib.name(s.agent)}</strong>
      <button class="id" title={'Copy session ID · '+s.id} onclick={()=>lib.copy(s!.id)}><span>{s.id.slice(0,8)}</span><Copy size={13}/></button>
      <button class="outline" title="Open in terminal (O)" onclick={()=>lib.open()}><SquareTerminal size={15}/>Open</button>
      <button class="primary" title="Move to… (M)" onclick={()=>lib.transfer()}><ArrowRightLeft size={15}/>Move to…</button>
    </div>
    <header>
      <div class="heading">
        <h1 title={title(s.title)}>{title(s.title)}</h1>
        <button class="icon" aria-pressed={s.pinned} title={(s.pinned?'Unpin':'Pin')+' session (P)'} disabled={lib.saving} onclick={()=>lib.pin()}>
          <Pin size={16} fill={s.pinned?'currentColor':'none'}/>
        </button>
        <button class="icon" title="Edit title, tags and note (E)" disabled={lib.saving} onclick={()=>lib.edit()}><Pencil size={16}/></button>
        <button class="icon trash" title="Delete session (Delete)" disabled={lib.saving} onclick={()=>lib.confirmDelete()}><Trash2 size={16}/></button>
      </div>
      {#if s.originalTitle!==null}
        <div class="original clip" title={s.originalTitle}>Original · {s.originalTitle}</div>
      {/if}
      {#if s.tags.length}
        <div class="tags">
          {#each s.tags as tag}
            <button class="clip" title={'Filter by #'+tag} onclick={()=>lib.filterBy('','',tag)}>#{tag}</button>
          {/each}
        </div>
      {/if}
      {#if s.note}
        <button class="note" title="Read or edit note (E)" onclick={()=>lib.edit()}>{s.note}</button>
      {/if}
      <div class="meta">
        {#if s.cwd}
          <span class="path" title={s.cwd}><Folder size={14}/><span class="clip">{s.cwd.slice(0,-16)}</span><span class="clip">{s.cwd.slice(-16)}</span></span>
        {/if}
        {#if s.gitBranch}<span title={s.gitBranch}><GitBranch size={14}/><span class="clip">{s.gitBranch}</span></span>{/if}
      </div>
      <div class="meta">
        {#if model}<span title={model}><Cpu size={14}/><span class="clip">{model}</span></span>{/if}
        {#if start}<span title={'Started '+new Date(start).toLocaleString()+(end?' · Last active '+new Date(end).toLocaleString():'')}><Clock3 size={14}/>{day(start)}, {time(start)}{end?' – '+(day(start)!==day(end)?day(end)+', ':'')+time(end):''}</span>{/if}
      </div>
      <div class="stats">
        <span title="Size on disk">{bytes(s.size)}</span>
        {#if detail}
          <span title="Messages"><MessagesSquare size={14}/>{detail.messageCount}<em>messages</em></span>
          <span title="Prompts"><MessageSquareText size={14}/>{detail.promptCount}<em>prompts</em></span>
          <span title="Tool calls"><Wrench size={14}/>{detail.toolCallCount}<em>tools</em></span>
          <span title={'Tokens · '+detail.tokens.input+' in · '+detail.tokens.output+' out · '+detail.tokens.cacheRead+' cached'}><ArrowDown size={13}/>{compact(detail.tokens.input)}<ArrowUp size={13}/>{compact(detail.tokens.output)}</span>
          <button disabled={!detail.filesTouched.length} aria-expanded={files} onclick={()=>files=!files}>
            <FileText size={14}/>{detail.filesTouched.length} files<ChevronDown class={files?'flip':''} size={13}/>
          </button>
        {/if}
      </div>
      {#if files&&detail}
        <div class="files">{#each detail.filesTouched as file}<div>{file}</div>{/each}</div>
      {/if}
    </header>
    {#key s.key}<Transcript/>{/key}
  {:else}
    <div class="empty">{lib.loading?'':'Select a session to read its transcript'}</div>
  {/if}
</main>

<style>
  main{display:flex;flex-direction:column;container-type:inline-size}
  .bar{gap:9px;padding:0 24px}
  strong{font-weight:560;white-space:nowrap}
  .id{color:var(--g6);font:12px var(--mono);margin-right:auto}
  .id:before{content:"";height:14px;width:1px;background:var(--g4);margin-right:6px}
  header{padding:23px 28px 0;border-bottom:1px solid var(--g3);max-height:50%;overflow:auto;flex-shrink:0}
  .heading{display:flex;align-items:flex-start;gap:3px;margin-bottom:12px}
  .heading button :global(svg){color:inherit}
  .heading [aria-pressed=true]{color:white}
  .trash:hover{color:var(--red)}
  .original{color:var(--g6);font-size:12px;margin:-6px 0 12px;user-select:text}
  .tags{display:flex;gap:4px 11px;flex-wrap:wrap;margin-bottom:9px}
  .tags button{display:block;height:22px;padding:0;color:var(--g8);font:12px var(--mono);max-width:100%}
  .note{display:-webkit-box;-webkit-line-clamp:2;line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;overflow-wrap:anywhere;text-align:left;white-space:pre-wrap;height:auto;font:13px/1.5 var(--sans);border-left:2px solid var(--g4);border-radius:0;color:var(--g8);margin:0 0 14px}
  h1{margin:0 auto 0 0;min-width:0;font-size:26px;line-height:1.22;font-weight:590;letter-spacing:-.9px;overflow-wrap:anywhere;display:-webkit-box;line-clamp:2;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;user-select:text}
  .meta,.meta>span,.stats,.stats span{display:flex;align-items:center}
  .meta{gap:20px;margin:8px 0;font:12px var(--mono);color:var(--g7)}
  .meta>span{gap:7px;min-width:0;white-space:nowrap;overflow:hidden;user-select:text}
  .meta .path{gap:0;max-width:65%}
  .path :global(svg){margin-right:7px}
  .path span:last-child{flex-shrink:0;max-width:88%}
  .stats{margin-top:16px;min-height:45px;border-top:1px solid var(--g3);gap:4px 16px;flex-wrap:wrap;font-size:12px;color:var(--g8)}
  header :global(svg),em{color:var(--g6);font-style:normal}
  .stats span{gap:5px}
  .stats button{margin-left:auto;padding:0 3px;font-size:12px;gap:5px}
  .files{padding:5px 0 14px;font:12px/1.9 var(--mono);color:var(--g7);user-select:text;overflow-wrap:anywhere}
  @container(max-width:660px){.stats{gap:12px}header{padding:18px 18px 0}.bar{padding:0 16px}.meta{gap:12px;font-size:11px}h1{font-size:23px}}
  @container(max-width:635px){em{display:none}}
  @container(max-width:570px){.id span,.id:before{display:none}.id{padding:0}.bar{gap:6px}.bar button{padding:0 7px}.meta{flex-wrap:wrap}.meta .path{max-width:100%}.stats{gap:10px}}
</style>
