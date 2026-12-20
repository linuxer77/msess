<script lang="ts">
  import { Copy, SquareTerminal, ArrowRightLeft, ChevronDown, Folder, GitBranch, Cpu, Clock3, MessagesSquare, Wrench, FileText, ArrowDown, ArrowUp, MessageSquareText } from '@lucide/svelte';
  import { lib } from '../state.svelte';
  import { title, compact, day, time } from '../format';
  import Mark from './Mark.svelte';
  import Transcript from './Transcript.svelte';
  const s = $derived(lib.active);
  const detail = $derived(lib.detail);
  const model = $derived(detail?.models.join(", ") || s?.model);
  const start = $derived(detail?.firstAt ?? s?.startedAt);
  const end = $derived(detail?.lastAt ?? s?.updatedAt);
  let files = $state(false);
  $effect(() => { if (s) files = false; });
</script>

<main>
  {#if s}
    <div class="bar">
      <Mark id={s.agent} size={19}/><strong>{lib.name(s.agent)}</strong>
      <button class="id" title={'Copy session ID · '+s.id} onclick={()=>lib.copy(s!.id)}><span>{s.id.slice(0,8)}</span><Copy size={13}/></button>
      <button class="outline" title="Open in terminal (O)" onclick={()=>lib.open()}><SquareTerminal size={15}/>Open</button>
      <button class="primary" title="Move to… (M)" onclick={()=>lib.transfer()}><ArrowRightLeft size={15}/>Move to…</button>
    </div>
    <header>
      <h1 title={title(s.title)}>{title(s.title)}</h1>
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
  h1{margin:0 0 14px;font-size:26px;line-height:1.22;font-weight:590;letter-spacing:-.9px;overflow-wrap:anywhere;display:-webkit-box;line-clamp:2;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;user-select:text}
  .meta,.meta>span,.stats,.stats span{display:flex;align-items:center}
  .meta{gap:20px;margin:8px 0;font:12px var(--mono);color:var(--g7)}
  .meta>span{gap:7px;min-width:0;white-space:nowrap;overflow:hidden;user-select:text}
  .meta .path{gap:0;max-width:65%}
  .path :global(svg){margin-right:7px}
  .path span:last-child{flex-shrink:0;max-width:88%}
  .stats{margin-top:16px;min-height:45px;border-top:1px solid var(--g3);gap:20px;font-size:12px;color:var(--g8)}
  header :global(svg),em{color:var(--g6);font-style:normal}
  .stats span{gap:5px}
  .stats button{margin-left:auto;padding:0 3px;font-size:12px;gap:5px}
  .files{padding:5px 0 14px;font:12px/1.9 var(--mono);color:var(--g7);user-select:text;overflow-wrap:anywhere}
  @container(max-width:660px){.stats{gap:12px}header{padding:18px 18px 0}.bar{padding:0 16px}.meta{gap:12px;font-size:11px}h1{font-size:23px}}
  @container(max-width:570px){em{display:none}.id span,.id:before{display:none}.id{padding:0}.bar{gap:6px}.bar button{padding:0 7px}.meta{flex-wrap:wrap}.meta .path{max-width:100%}.stats{gap:10px}}
</style>
