<script lang="ts">
  import { ChevronRight, Brain, FileText, SquareTerminal, PencilLine, Wrench, FilePlus, Image, Paperclip, TriangleAlert, CornerDownRight } from '@lucide/svelte';
  import type { BlockView } from '../types';
  import { api } from '../api';
  import { markdown } from '../markdown';
  import { lib } from '../state.svelte';
  import Block from "./Block.svelte";
  type Result = { index: number; number: number; block: Extract<BlockView, { kind: 'toolResult'; }>; };
  let { block: b, index, number, assistant, result, showResult = false, hit }: {
    block: BlockView; index: number; number: number; assistant: boolean; result?: Result; showResult?: boolean; hit: number | null;
  } = $props();
  let open = $state(false), full = $state<string>(), loading = $state(false);
  const force = $derived(hit === index || !!result && hit === result.index);
  $effect(() => { if (force) open = true; });
  async function more() {
    loading = true;
    try { full = await api.blockFull(lib.active!.key, index, number); }
    catch (e) { lib.notify(e); }
    finally { loading = false; }
  }
  const icons: Record<string, typeof FileText> = { Read: FileText, Write: FilePlus, Edit: PencilLine, Bash: SquareTerminal };
</script>

{#snippet expand()}
  {#if 'truncated' in b&&b.truncated&&full===undefined}
    <button class="more" onclick={more} disabled={loading}>{loading?'Loading…':'Show more'}</button>
  {/if}
{/snippet}
{#if b.kind==='text'}
  {#if assistant}
    <div class="prose">{@html markdown(full??b.text)}</div>
  {:else}
    <div class="prompt">{full??b.text}</div>
  {/if}
  {@render expand()}
{:else if b.kind==='artifact'||b.kind==='image'}
  <div class="attachment">
    {#if b.kind==='image'}<Image size={15}/>{b.mediaType}
    {:else}<Paperclip size={15}/>{b.name}{/if}
  </div>
{:else if b.kind==='thinking'}
  <button class="thought" disabled={b.redacted} aria-expanded={open} onclick={()=>open=!open}>
    <Brain size={15}/>{b.redacted?'Thinking · redacted':'Thinking'}
    {#if !b.redacted}<ChevronRight size={13} class={open?'rotate':''}/>{/if}
  </button>
  {#if open&&!b.redacted}<div class="reason">{full??b.text}</div>{@render expand()}{/if}
{:else if b.kind==='toolCall'}
  {const Icon=$derived(icons[b.name]??Wrench)}
  <button class="tool" aria-expanded={open} onclick={()=>open=!open}>
    <Icon size={15}/><b class="clip">{b.name}</b><span class="clip">{b.summary}</span>
    {#if result?.block.isError}<TriangleAlert size={14} class="error"/>{/if}
    <ChevronRight size={14} class={open?'rotate':''}/>
  </button>
  {#if open}
    <div class="body">
      {#if full||b.detail}<pre>{full??b.detail}</pre>{/if}
      {@render expand()}
      {#each b.edits as edit}
        <div class="diff">
          {#each [edit.old,edit.new] as part,i}
            {#each part.split('\n') as line}
              <div class={{add:i===1}}><span>{i?'+':'−'}</span>{line}</div>
            {/each}
          {/each}
        </div>
      {/each}
    </div>
  {/if}
  {#if result&&(open||showResult)}
    <div class={["nested",{match:hit===result.index,picked:lib.range&&result.index>=lib.range[0]&&result.index<lib.range[1]}]} id={'msg-'+result.index}>
      <button class="index" title="Select result" onclick={e=>lib.choose(result.index,e.shiftKey)}>{result.index+1}</button>
      <Block block={result.block} index={result.index} number={result.number} assistant={false} {hit}/>
    </div>
  {/if}
{:else}
  <button class={["tool result",{error:b.isError}]} aria-expanded={open} onclick={()=>open=!open}>
    <CornerDownRight size={14}/>{b.isError?'Tool error':'Result'}
    <span class="clip">{b.text.slice(0,160)}</span>
    <ChevronRight size={14} class={open?'rotate':''}/>
  </button>
  {#if open}<div class="body"><pre>{full??b.text}</pre>{@render expand()}</div>{/if}
{/if}

<style>
  .prompt,.reason{white-space:pre-wrap}
  .prompt{font-weight:490}
  .reason{color:var(--g7);font-style:italic}
  .attachment,.thought{display:flex;align-items:center;gap:7px;color:var(--g6);font-size:13px}
  .thought{padding:0;height:24px;font-style:italic;font-weight:400}
  .thought:disabled{opacity:1}
  .tool{width:100%;justify-content:start;color:var(--g7);gap:10px;padding:0 10px;height:36px;border-radius:0;border-bottom:1px solid var(--g3);font:12px var(--mono);text-align:left}
  .tool b{font-weight:550;color:var(--g8);max-width:46%;flex-shrink:0}
  .tool span{flex:1;color:var(--g6)}
  .body{font:12.5px/1.65 var(--mono);color:var(--g7);overflow:auto}
  pre{margin:0;padding:10px 12px;white-space:pre-wrap;overflow-wrap:anywhere;max-height:360px;overflow:auto}
  .diff{overflow:auto;max-height:360px}
  .diff div{display:flex;white-space:pre;min-width:max-content;background:#121212;color:#aaa}
  .diff .add{background:#252525;color:#fff}
  .diff span{width:32px;text-align:center;user-select:none}
  .nested{position:relative}
  .nested .index{position:absolute;right:calc(100% + 8px);top:6px}
  .nested.picked .index{background:white;color:black}
  .nested.match,.nested:has(.index:focus){outline:1px solid var(--g6)}
  .result{padding-left:25px}
  .more{font-size:12px;text-decoration:underline}
  .prose :global(:is(p,h3,ul,ol,pre)){margin:0 0 10px}
  .prose :global(:last-child){margin-bottom:0}
  .prose :global(h3){font-size:16px}
  .prose :global(strong){font-weight:610}
  .prose :global(:is(ul,ol)){padding-left:20px}
  .prose :global(li){margin:3px 0}
  .prose :global(li::marker){color:var(--g6)}
  .prose :global(code){font: .91em var(--mono);background:var(--g3);padding:1px 4px;border-radius:3px}
  .prose :global(pre){background:var(--g1);border:1px solid var(--g3);border-radius:3px;overflow:auto;padding:14px;max-height:420px}
  .prose :global(pre code){background:none;padding:0}
</style>
