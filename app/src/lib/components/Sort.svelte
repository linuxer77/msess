<script lang="ts">
  import { ArrowDownWideNarrow, ChevronDown } from '@lucide/svelte';
  import type { SortKey } from '../types';
  let { value, change }: { value: SortKey; change: (sort: SortKey) => void } = $props();
  const options = {
    recent: 'Recent activity', oldest: 'Oldest activity', started: 'Newest started',
    size: 'Largest', title: 'Name A–Z'
  };
</script>

<label title="Sort sessions (S)">
  <ArrowDownWideNarrow size={15}/>{options[value]}<ChevronDown size={13}/>
  <select aria-label="Sort sessions" {value} onchange={e=>change(e.currentTarget.value as SortKey)}
    onkeydown={e=>{if(e.key==='Escape')e.currentTarget.blur()}}>
    {#each Object.entries(options) as [key, name]}<option value={key}>{name}</option>{/each}
  </select>
</label>

<style>
  label{position:relative;display:inline-flex;align-items:center;gap:7px;font-size:13px;letter-spacing:0;font-weight:550;height:31px;white-space:nowrap}
  label :global(svg){color:var(--g7)}
  label:focus-within{outline:1px solid var(--g7);outline-offset:3px}
  select{position:absolute;inset:0;width:100%;opacity:0;cursor:pointer;color-scheme:dark;font:13px var(--sans)}
</style>
