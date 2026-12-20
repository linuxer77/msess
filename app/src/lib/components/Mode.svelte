<script lang="ts">
  import type { TransferMode } from '../types';
  import { Copy, ArrowRightLeft } from '@lucide/svelte';
  let { mode = $bindable() }: { mode: TransferMode; } = $props();
</script>
<div>
  <button type="button" aria-pressed={mode==='copy'} onclick={()=>mode='copy'}><Copy size={14}/>Copy</button>
  <button type="button" aria-pressed={mode==='move'} onclick={()=>mode='move'}><ArrowRightLeft size={14}/>Move</button>
</div>
<style>
  div{display:flex;border:1px solid var(--g4);border-radius:4px;padding:3px}
  button{width:50%;color:var(--g7)}
  button[aria-pressed=true]{background:var(--g3);color:white}
</style>
