<script lang="ts">
  import { X, Plus } from '@lucide/svelte';
  import { lib } from '../state.svelte';
  import { errorMessage } from '../api';
  import { title } from '../format';
  import type { AnnotationPatch } from '../types';

  const session = lib.source!;
  let name = $state(session.title ?? ''), note = $state(session.note ?? '');
  let tags = $state([...session.tags]), draft = $state(''), error = $state('');
  let input: HTMLInputElement;
  const tag = $derived(draft.trim().replace(/^#+/, '').replace(/\s+/g, '-').toLowerCase());
  const suggestions = $derived(lib.tags.filter(t=>!tags.includes(t.name)&&t.name.includes(tag)).slice(0,6));
  const issue = $derived(
    name !== session.title && [...name.trim()].length > 200 ? 'Keep the title within 200 characters.' :
    [...note.trim()].length > 4000 ? 'Keep the note within 4,000 characters.' :
    [...tag].length > 40 ? 'Keep each tag within 40 characters.' :
    tags.length >= 20 && tag && !tags.includes(tag) ? 'A session can have up to 20 tags.' : ''
  );

  function add(value: string) {
    if (!value || [...value].length > 40 || tags.length >= 20) return;
    if (!tags.includes(value)) tags.push(value);
    draft = '';
    input.focus();
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (issue || lib.busy) return;
    add(tag);
    const patch: AnnotationPatch = {};
    if (name !== (session.title ?? '')) patch.title = name.trim() || null;
    if (note !== (session.note ?? '')) patch.note = note.trim() || null;
    if (tags.join(' ') !== session.tags.join(' ')) patch.tags = [...tags];
    lib.busy = true;
    try {
      if (Object.keys(patch).length) await lib.annotate(session.key, patch);
      lib.sheet = undefined;
    } catch (e) { error = errorMessage(e); }
    finally { lib.busy = false; }
  }
</script>

<form onsubmit={save}>
  <h1>Edit session</h1>
  <p>Saved only in msess. Your agent’s files stay unchanged.</p>
  <fieldset disabled={lib.busy}>
    <label for="rename">Title</label>
    <input id="rename" bind:value={name} placeholder="Use the original title"/>
    <div class="original">
      {#if session.originalTitle!==null}
        <span>Original · {title(session.originalTitle)}</span>
      {:else}<span>Clear to use the agent’s title.</span>{/if}
      <button type="button" disabled={!name} onclick={()=>name=''}>Restore original</button>
    </div>
    <label for="tag">Tags</label>
    {#if tags.length}
      <div class="tags">
        {#each tags as t}
          <button type="button" title={'Remove #'+t} onclick={()=>tags=tags.filter(v=>v!==t)}><span class="clip">#{t}</span><X size={12}/></button>
        {/each}
      </div>
    {/if}
    <div class="add">
      <input id="tag" bind:this={input} bind:value={draft} placeholder="Add a tag" onkeydown={e=>{
        if(e.key==='Enter'&&!e.isComposing){e.preventDefault();add(tag)}
      }}/>
      <button type="button" disabled={!tag||[...tag].length>40||tags.length>=20} onclick={()=>add(tag)}><Plus size={14}/>Add</button>
    </div>
    {#if suggestions.length&&tags.length<20}
      <div class="suggestions">
        {#each suggestions as t}
          <button type="button" title={'Add #'+t.name} onclick={()=>add(t.name)}><span class="clip">#{t.name}</span></button>
        {/each}
      </div>
    {/if}
    <label for="note">Note</label>
    <textarea id="note" rows="5" bind:value={note} placeholder="Where did you leave off?"></textarea>
  </fieldset>
  {#if issue||error}<div class="error" role="alert">{issue||error}</div>{/if}
  <div class="actions">
    <button type="button" onclick={()=>lib.close()}>Cancel</button>
    <button class="primary" disabled={lib.busy||!!issue}>{lib.busy?'Saving…':'Save changes'}</button>
  </div>
</form>

<style>
  h1{margin-bottom:8px}
  fieldset{border:0;margin:0;padding:0;min-width:0}
  label{display:block;margin:16px 0 7px}
  input,textarea{width:100%;display:block;color:white;background:black;border:1px solid var(--g4);border-radius:3px;padding:9px 10px;font:13px/1.5 var(--sans);user-select:text;-webkit-user-select:text;resize:vertical}
  .original,.tags,.suggestions,.add{display:flex;align-items:center;gap:6px}
  .original,.suggestions{margin-top:5px;font-size:12px;color:var(--g7)}
  .original span{overflow-wrap:anywhere;max-height:68px;overflow:auto}
  .original button{margin-left:auto;flex:none}
  .tags,.suggestions{flex-wrap:wrap}
  .tags{margin-bottom:8px}
  .tags button,.suggestions button{font:12px var(--mono);max-width:100%;height:26px;padding:0 6px}
  .tags button{background:var(--g3)}
  .add button{flex:none}
</style>
