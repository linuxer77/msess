<script lang="ts">
  import { tick } from 'svelte';
  import { UserRound, ArrowUp, ArrowDown, X, TextSelect, ArrowRightLeft } from '@lucide/svelte';
  import { lib } from '../state.svelte';
  import { time } from '../format';
  import Block from './Block.svelte';
  import Mark from './Mark.svelte';
  import type { BlockView } from '../types';

  let pane: HTMLDivElement;
  let hit = $state<number | null>(null), current = $state(1);
  const total = $derived(lib.detail?.messageCount ?? 0);
  const selectingRange = $derived(lib.choosing || !!lib.range);
  const groups = $derived.by(() => {
    const calls = new Set<string>();
    const results = new Map<string, { index: number; number: number; block: Extract<BlockView, { kind: 'toolResult'; }>; }>();
    const hidden = new Set<BlockView>();
    const rows = lib.messages.filter(m => {
      m.blocks.forEach((block, number) => {
        if (block.kind === 'toolCall') calls.add(block.id);
        if (block.kind === 'toolResult' && calls.has(block.toolUseId) && m.blocks.length === 1 && !results.has(block.toolUseId)) {
          results.set(block.toolUseId, { index: m.index, number, block });
          hidden.add(block);
        }
      });
      return !hidden.has(m.blocks[0]);
    });
    return { rows, results };
  });
  function inRange(index: number) { return lib.range && index >= lib.range[0] && index < lib.range[1]; }
  function onScroll() {
    if (!pane) return;
    if (pane.scrollHeight - pane.clientHeight - pane.scrollTop < 480 && !lib.transcriptError) lib.more();
    const top = pane.getBoundingClientRect().top;
    const nodes = pane.querySelectorAll('article');
    let lo = 0, hi = nodes.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (nodes[mid].getBoundingClientRect().bottom < top + 1) lo = mid + 1;
      else hi = mid;
    }
    current = Number(nodes[lo]?.dataset.index ?? 0) + 1;
  }
  async function reveal(index: number) {
    hit = index;
    await tick();
    if (!pane?.isConnected || lib.jump !== index) return;
    const el = pane.querySelector<HTMLElement>('#msg-' + index);
    el?.scrollIntoView({ block: 'center' });
    requestAnimationFrame(() => {
      if (pane?.isConnected && lib.jump === index) {
        el?.scrollIntoView({ block: 'center' });
        lib.jump = null;
      }
    });
  }
  $effect(() => {
    if (!lib.detail || lib.transcriptError || lib.fetching) return;
    if (lib.jump !== null && lib.jump >= lib.messages.length && lib.messages.length < total) lib.more();
    else if (lib.jump !== null) void reveal(lib.jump);
    else if (lib.messages.length < total && pane.scrollHeight <= pane.clientHeight) lib.more();
  });
</script>

<div id="transcript" role="region" aria-label="Transcript" tabindex="-1" bind:this={pane} onscroll={onScroll}>
  {#if lib.transcriptError}
    <div class="empty"><button class="outline" onclick={()=>lib.select(lib.active!)}>Retry transcript</button></div>
  {:else if !lib.detail}<div class="empty">Loading transcript…</div>
  {:else if !total}<div class="empty">No messages</div>
  {:else}
    <div class="stream">
      {#each groups.rows as m,i (m.index)}
        {const user=$derived(m.role==='user'&&m.blocks.some(b=>b.kind!=='toolResult'))}
        {const cont=$derived(i>0&&!user&&groups.rows[i-1].role==='assistant'&&m.blocks.every(b=>b.kind==='toolCall'))}
        <article class={{user,cont,picked:inRange(m.index),hit:hit===m.index}} id={'msg-'+m.index} data-index={m.index}>
          <button class="index" title={'Select message '+(m.index+1)+' · Shift-click to extend'} onclick={e=>lib.choose(m.index,e.shiftKey)}>{String(m.index+1).padStart(2,'0')}</button>
          <div class="content">
            {#if !cont}
              <div class="speaker">
                {#if user}<UserRound size={15}/>You
                {:else if m.role==='assistant'}<Mark id={lib.active!.agent} size={17}/>{lib.name(lib.active!.agent)}
                {:else}Tool output{/if}
                <time title={new Date(m.timestamp).toLocaleString()}>{time(m.timestamp)}</time>
              </div>
            {/if}
            {#each m.blocks as block,number}
              {const result=$derived(block.kind==='toolCall'?groups.results.get(block.id):undefined)}
              <Block {block} index={m.index} {number} assistant={m.role==='assistant'} {result} showResult={selectingRange} {hit}/>
            {/each}
          </div>
        </article>
      {/each}
      {#if lib.fetching}<div class="loading">Loading messages…</div>{/if}
    </div>
  {/if}
</div>
<footer>
  {#if lib.range}
    <button title="Cancel selection" onclick={()=>lib.clearRange()}><X size={14}/></button>
    Messages {lib.range[0]+1}–{lib.range[1]}
    <button class="primary" onclick={()=>lib.transfer()}><ArrowRightLeft size={14}/>Move to…</button>
  {:else}
    <button onclick={()=>lib.choosing?lib.clearRange():lib.choosing=true}><TextSelect size={15}/>{lib.choosing?'Cancel selection':'Select range'}</button>
    {#if lib.choosing}<span>Pick two indices</span>{/if}
  {/if}
  <span class="position">{lib.jump!==null&&lib.fetching?'Loading '+lib.messages.length:total?current:0} / {total}</span>
  <button class="icon" title="First message" onclick={()=>pane.scrollTo(0,0)}><ArrowUp size={15}/></button>
  <button class="icon" title="Last message" disabled={!total} onclick={()=>lib.jump=total-1}><ArrowDown size={15}/></button>
</footer>

<style>
  #transcript{overflow:auto;-webkit-user-select:text;flex:1;user-select:text;outline:none;scroll-padding:12px}
  #transcript:focus-visible{box-shadow:inset 0 0 0 1px var(--g4)}
  .stream{max-width:calc(78ch + 104px);padding:24px 32px 40px 16px;margin:0 auto;font-size:14.5px;line-height:1.62}
  article{display:grid;grid-template-columns:44px minmax(0,1fr);content-visibility:auto;contain-intrinsic-size:auto 124px;overflow-wrap:anywhere}
  article+article{margin-top:24px}
  article.cont{margin-top:0;contain-intrinsic-size:auto 36px}
  .content{padding-left:16px;min-width:0;color:#e1e1e1}
  .user .content{border-left:2px solid white;padding:1px 0 1px 14px;color:white}
  .speaker{display:flex;align-items:center;gap:7px;font-size:13px;color:white;font-weight:600;line-height:20px;margin-bottom:9px;user-select:none}
  .speaker time{font:11px var(--mono);color:var(--g6);margin-left:5px}
  .content :global(.thought){margin:-3px 0 8px}
  .content :global(.tool){background:var(--g1)}
  .content :global(.tool:hover){background:var(--g2)}
  .content :global(.prose+.tool){margin-top:14px;border-top:1px solid var(--g3)}
  article>.index{justify-self:start;align-self:start}
  .cont>.index{margin-top:6px}
  .picked,.hit{background:var(--g2)}
  .picked>.index,.hit>.index{background:white;color:black}
  footer{display:flex;align-items:center;gap:5px;min-height:44px;border-top:1px solid var(--g3);padding:0 18px;font-size:12px;color:var(--g7)}
  footer button{font-size:12px;height:26px}
  .position{margin:0 8px 0 auto;font:11px var(--mono)}
  .loading{padding:12px;font:12px var(--mono)}
  @media(max-width:1150px){.stream{padding:18px 20px 32px 8px}article{grid-template-columns:34px minmax(0,1fr)}.content{padding-left:12px}.user .content{padding-left:10px}}
</style>
