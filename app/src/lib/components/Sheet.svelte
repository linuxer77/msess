<script lang="ts">
  import { onMount } from 'svelte';
  import { X } from '@lucide/svelte';
  import Edit from './Edit.svelte';
  import Delete from './Delete.svelte';
  import Search from './Search.svelte';
  import Mode from './Mode.svelte';
  import Transfer from './Transfer.svelte';
  import { api, errorMessage } from '../api';
  import { modifier } from '../format';
  import { lib } from '../state.svelte';

  let dialog: HTMLDialogElement;
  let settings = $state({ ...lib.settings }), error = $state('');
  const keys = [
    [modifier + ' K or /', 'Search sessions and messages'], ['J K / ↓ ↑', 'Navigate sessions'], ['Enter', 'Focus transcript'],
    ['S', 'Focus sort · use ↑ ↓ to choose'], ['P', 'Pin or unpin session'], ['E', 'Edit title, tags and note'],
    ['D', 'Open or close cleanup'], ['Delete', 'Review deletion of selected sessions'],
    ['O', 'Open in terminal'], ['M', 'Move or copy'], ['R', 'Rescan library'], ['Shift + click', 'Extend message selection'], ['Esc', 'Close or clear selection'], ['?', 'Show shortcuts']
  ];
  onMount(() => {
    dialog.showModal();
    dialog.querySelector<HTMLElement>(lib.sheet==='delete'?'.cancel':'input, .target, .primary')?.focus();
    return () => dialog.close();
  });
  async function save(e: SubmitEvent) {
    e.preventDefault(); lib.busy = true;
    try {
      lib.settings = await api.setSettings({ ...settings, terminal: settings.terminal.trim() });
      lib.sheet = undefined;
    } catch (e) { error = errorMessage(e); }
    finally { lib.busy = false; }
  }
</script>

<dialog bind:this={dialog} aria-label={lib.sheet} class={{search:lib.sheet==='search'}}
  oncancel={e=>{e.preventDefault();lib.close()}}
  onclick={e=>{if(e.target===dialog)lib.close()}}>
  <div class="sheet">
    <button class="icon close" title="Close" disabled={lib.busy} onclick={()=>lib.close()}><X size={17}/></button>
    {#if lib.sheet==='search'}<Search/>
    {:else if lib.sheet==='edit'}<Edit/>
    {:else if lib.sheet==='delete'}<Delete/>
    {:else if lib.sheet==='transfer'}<Transfer/>
    {:else if lib.sheet==='settings'}
      <form onsubmit={save}>
        <h1>Settings</h1>
        <label>Terminal<input placeholder="auto-detect" bind:value={settings.terminal}/></label>
        <p>kitty, ghostty, wezterm, iTerm, wt</p>
        <div class="label">Default transfer mode</div>
        <div id="mode"><Mode bind:mode={settings.defaultMode}/></div>
        {#if error}<div class="error">{error}</div>{/if}
        <div class="actions">
          <button type="button" onclick={()=>lib.close()}>Cancel</button>
          <button class="primary" type="submit" disabled={lib.busy}>Save settings</button>
        </div>
      </form>
    {:else}
      <h1>Keyboard shortcuts</h1>
      {#each keys as [key,action]}<div class="key">{action}<kbd>{key}</kbd></div>{/each}
    {/if}
  </div>
</dialog>

<style>
  dialog{padding:0;width:440px;max-height:85vh;background:var(--g1);color:white;border:1px solid var(--g4);border-radius:4px;animation:enter 150ms ease-out;outline:none}
  dialog::backdrop{background:rgb(0 0 0 / .73)}
  dialog.search{width:570px;margin-top:12vh}
  .sheet{padding:24px}
  .close{position:absolute;right:12px;top:12px}
  label,.label{display:block;margin:18px 0 8px}
  input{display:block;margin-top:8px;border:1px solid var(--g4);padding:10px;width:100%;background:black;font:13px var(--mono)}
  p{margin:0}
  .key{display:flex;justify-content:space-between;align-items:center;border-top:1px solid var(--g3);height:42px}
  @keyframes enter{from{opacity:0;transform:translateY(5px)}}
</style>
