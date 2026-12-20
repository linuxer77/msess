<script lang="ts">
  import { tick } from 'svelte';
  import { api, errorMessage, inTauri } from '../api';
  import type { DeleteResult } from '../types';
  import { bytes, title } from '../format';
  import { lib } from '../state.svelte';
  import Mark from './Mark.svelte';

  const rows = lib.removal;
  const byKey = new Map(rows.map(row => [row.key, row]));
  const archive = rows.some(row=>row.harness==='opencode');
  let permanent = $state(false), acknowledged = $state(false), force = $state(false);
  let result = $state.raw<DeleteResult>(), error = $state('');
  let done = $state<HTMLButtonElement>();
  const count = rows.length+' session'+(rows.length===1?'':'s');

  async function remove() {
    if (lib.busy || (permanent && !acknowledged)) return;
    lib.busy = true; error = '';
    try {
      const response = await api.deleteSessions({keys: rows.map(r=>r.key), permanent, force});
      // The mock counts all measured bytes. Native already excludes archives.
      if (!inTauri && !permanent) {
        for (const key of response.deleted) {
          const row = byKey.get(key);
          if (row?.harness === 'opencode') response.freed -= row.size ?? 0;
        }
      }
      result = response;
      lib.afterDelete?.(response.deleted);
      await lib.refreshLibrary();
    } catch (e) { error = errorMessage(e); }
    finally { lib.busy = false; }
    await tick();
    done?.focus();
  }
</script>

{#if result}
  <h1>{bytes(result.freed)} freed</h1>
  <p>{result.deleted.length} of {count} {permanent?'deleted permanently':'removed'} · {result.skipped.length} skipped</p>
  {#if archive&&!permanent}<p>OpenCode archives trashed sessions and frees no space.</p>{/if}
  {#if result.skipped.length}
    <h2>Skipped</h2>
    <div class="review">
      {#each result.skipped as item}
        {const row=$derived(byKey.get(item.key))}
        <div>
          <strong>{row?title(row.title):item.key}</strong>
          {#if row}<code>{lib.name(row.agent)} · {row.id.slice(0,8)}</code>{/if}
          <p>{item.reason}</p>
        </div>
      {/each}
    </div>
  {/if}
  <div class="actions"><button bind:this={done} class="primary" disabled={lib.busy} onclick={()=>lib.close()}>Done</button></div>
{:else}
  <h1>Delete {count}?</h1>
  <div class="review">
    {#each rows as row}
      <div class="item" title={title(row.title)+' · '+lib.name(row.agent)}>
        <Mark id={row.agent}/><span class={{clip:rows.length>1}}>{title(row.title)}</span><code>{bytes(row.size)}</code>
      </div>
    {/each}
  </div>
  <fieldset disabled={lib.busy}>
    <div class="mode">
      <button aria-pressed={!permanent} onclick={()=>{permanent=false;acknowledged=false}}>Move to Trash</button>
      <button aria-pressed={permanent} onclick={()=>permanent=true}>Delete permanently</button>
    </div>
    {#if permanent}
      <label class="error"><input type="checkbox" bind:checked={acknowledged}/>I understand this bypasses Trash and cannot be undone.</label>
    {:else}
      <p>Session files go to the system Trash. OpenCode archives trashed sessions and frees no space.</p>
    {/if}
    <p>msess removes your pins, tags, notes and renames for these sessions.</p>
    <label><input type="checkbox" bind:checked={force}/>Include recently active sessions</label>
    <p class="detail">By default, sessions written to in the last 2 minutes are skipped. They may still be open.</p>
  </fieldset>
  {#if error}<div class="error" role="alert">{error}</div>{/if}
  <div class="actions">
    <button class="cancel" disabled={lib.busy} onclick={()=>lib.close()}>Cancel</button>
    <button class={['primary',{danger:permanent}]} disabled={lib.busy||(permanent&&!acknowledged)} onclick={remove}>
      {lib.busy?'Removing…':permanent?'Delete permanently':'Move to Trash'}
    </button>
  </div>
{/if}

<style>
  fieldset{border:0;padding:0;margin:0;min-width:0}
  .review{max-height:24vh;overflow:auto;border-block:1px solid var(--g3);user-select:text;overflow-wrap:anywhere}
  .review>div{padding:9px 0}
  .review>div+div{border-top:1px solid var(--g3)}
  .review strong{display:block;margin-bottom:3px}
  .review p{margin:4px 0 0}
  .item{display:flex;gap:9px;align-items:center}
  code{margin-left:auto;white-space:nowrap;font-size:12px;color:var(--g7)}
  .mode{display:flex;border:1px solid var(--g4);border-radius:4px;padding:3px;margin:18px 0 12px}
  .mode button{width:50%;color:var(--g7)}
  .mode button[aria-pressed=true]{background:var(--g3);color:white}
  .mode button:last-child[aria-pressed=true]{color:var(--red)}
  label{display:flex;gap:9px;align-items:baseline;line-height:1.5;margin-top:16px}
  .detail{font-size:12px;margin:4px 0 0 23px}
</style>
