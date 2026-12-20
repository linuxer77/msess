<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { ArrowRight, ChevronRight, Copy, SquareTerminal, TriangleAlert } from '@lucide/svelte';
  import { api, errorMessage } from '../api';
  import { command, title } from '../format';
  import { lib } from '../state.svelte';
  import type { TransferResult, TransferMode } from '../types';
  import Mark from './Mark.svelte';
  import Mode from './Mode.svelte';

  const s = $derived(lib.source!);
  let total = $state<number>(), mode = $state<TransferMode>('copy'), full = $state(false), error = $state(''), result = $state<TransferResult>(), copied = $state(false);
  const target = $derived(lib.agents.find(a => a.id === lib.target));
  const count = $derived(lib.selection ? lib.selection[1] - lib.selection[0] : total);
  onMount(async () => {
    mode = lib.settings.defaultMode;
    try { total = lib.detail?.summary.key === s.key ? lib.detail.messageCount : (await api.sessionDetail(s.key)).messageCount; }
    catch (e) { error = errorMessage(e); }
  });
  $effect(() => {
    const next = result || target ? '.primary' : '.target';
    if (!lib.busy && (!target || count !== undefined)) {
      tick().then(() => document.querySelector<HTMLButtonElement>('dialog ' + next)?.focus());
    }
  });
  async function confirm() {
    if (lib.busy || !target || count === undefined) return;
    lib.busy = true; error = '';
    try {
      if (result) {
        const terminal = await (result.key ? api.openSession(result.key) : api.openAgentSession(result.target, result.id, result.cwd));
        lib.notify('Opened in ' + terminal, false);
        lib.sheet = undefined;
      } else {
        result = await api.transfer({ key: s.key, target: target.id, mode, range: lib.selection, fullHistory: full });
        lib.agent = ''; lib.project = ''; lib.tag = ''; lib.pinned = false; lib.filter = '';
        await lib.scan(false, true);
      }
    } catch (e) { error = errorMessage(e); }
    finally { lib.busy = false; }
  }
  function keydown(e: KeyboardEvent) {
    if (!target && ['ArrowDown', 'ArrowUp'].includes(e.key)) {
      e.preventDefault();
      const options = Array.from(document.querySelectorAll<HTMLButtonElement>('dialog .target'));
      const i = options.findIndex(button => button === document.activeElement);
      options[(i + (e.key === 'ArrowUp' ? -1 : 1) + options.length) % options.length]?.focus();
    }
    if (e.key === 'Enter' && target) {
      if (e.repeat) { e.preventDefault(); return; }
      if (e.target instanceof HTMLButtonElement && !e.target.matches('.primary,[aria-pressed]')) return;
      e.preventDefault(); confirm();
    }
  }
</script>

<svelte:window onkeydown={keydown}/>
{#if result}
  <div class="route"><Mark id={result.target} size={24}/>{result.sourceRemoved?'Moved':'Copied'} to {lib.name(result.target)}</div>
  <p>{title(s.title)} · {result.messagesCarried} messages</p>
  <h2>Resume command</h2>
  <div class="command">
    <code>{command(result.resumeCommand)}</code>
    <button class="icon" title="Copy resume command" onclick={async()=>{
      try{await navigator.clipboard.writeText(command(result!.resumeCommand));copied=true}
      catch(e){error=errorMessage(e)}
    }}><Copy size={15}/></button>
  </div>
  {#if copied}<p>Copied</p>{/if}
  <div class="actions">
    <button onclick={()=>lib.close()}>Done</button>
    <button class="primary" disabled={lib.busy} onclick={confirm}><SquareTerminal size={15}/>Open in terminal</button>
  </div>
{:else if target}
  <div class="route"><Mark id={s.agent} size={21}/>{lib.name(s.agent)} <ArrowRight size={18}/><Mark id={target.id} size={21}/>{target.name}</div>
  <p>{title(s.title)}</p>
  <p>{#if lib.selection}Messages {lib.selection[0]+1}–{lib.selection[1]} of {total??'…'} · {count} selected{:else}Entire session · {total??'…'} messages{/if}</p>
  <Mode bind:mode/>
  {#if mode==='copy'}<p>Keeps the original in {lib.name(s.agent)}.</p>
  {:else}
    <p class="error"><TriangleAlert size={14}/> {s.agent==='opencode'?'Archives':'Removes'} the entire original session in {lib.name(s.agent)}.{lib.selection?' Only the selected messages will carry over.':''}</p>
  {/if}
  <label class="full"><input type="checkbox" bind:checked={full}/>Carry the full history</label>
  <p class="detail">{full?'Everything, including what the agent had already compacted and every tool output in full. Uses far more of the target\'s quota.':'Starts from what the agent was working with: its last compaction summary and recent turns. Old tool output is shortened and old images dropped.'}</p>
  {#if !target.installed}<p>{target.name} CLI is not installed. Install it before opening the session.</p>{/if}
  {#if count&&count>=500}<p>Long session. Transfer may take a while.</p>{/if}
  <div class="actions">
    <button disabled={lib.busy} onclick={()=>{lib.target='';error=''}}>Back</button>
    <button class={["primary",{danger:mode==='move'}]} disabled={lib.busy||count===undefined} onclick={confirm}>
      {lib.busy?'Transferring…':mode==='copy'?'Copy session':'Move session'} ↵
    </button>
  </div>
{:else}
  <h1>Move to…</h1>
  <p>{title(s.title)}</p>
  {#each lib.agents.filter(a=>a.writable&&a.id!==s.agent) as a}
    <button class="target" onclick={()=>lib.target=a.id}><Mark id={a.id}/>{a.name}<span>{a.installed?'':'CLI not installed'}</span><ChevronRight size={14}/></button>
  {:else}<p>No other writable agents.</p>{/each}
{/if}
{#if error}<div class="error" role="alert">{error}</div>{/if}

<style>
  .route{display:flex;align-items:center;gap:10px;font-size:16px;font-weight:560;margin:0 24px 20px 0}
  .target{width:100%;height:44px;justify-content:start;gap:12px}
  .target span{margin-left:auto;color:var(--g6);font-size:12px}
  .command{display:flex;align-items:center;gap:12px;background:black;border:1px solid var(--g3);padding:10px 14px;margin-top:10px}
  code{user-select:text;overflow-wrap:anywhere;flex:1}
  .full{display:flex;gap:9px;align-items:baseline;line-height:1.5;margin-top:16px}
  .detail{font-size:12px;margin:4px 0 0 23px}
</style>
