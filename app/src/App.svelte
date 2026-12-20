<script lang="ts">
  import { onMount } from 'svelte';
  import { X } from '@lucide/svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import Sessions from './lib/components/Sessions.svelte';
  import Viewer from './lib/components/Viewer.svelte';
  import Sheet from './lib/components/Sheet.svelte';
  import Mark from './lib/components/Mark.svelte';
  import { lib } from './lib/state.svelte';
  import { api, onTitlesUpdated } from './lib/api';
  import { title } from './lib/format';

  onMount(() => {
    lib.scan();
    const unlisten = onTitlesUpdated(() => lib.refreshTitles());
    api.getSettings().then(settings => lib.settings = settings).catch(e => lib.notify(e));
    return () => { unlisten.then(stop => stop()); };
  });
  function keyboard(e: KeyboardEvent) {
    if (!lib.status || lib.sheet || e.defaultPrevented || e.altKey) return;
    const key = e.key.toLowerCase();
    const typing = e.target instanceof HTMLInputElement;
    if (e.metaKey || e.ctrlKey) {
      if (key === 'k') { e.preventDefault(); lib.sheet = 'search'; }
      return;
    }
    if (typing && key === 'escape') { (e.target as HTMLInputElement).blur(); return; }
    if (typing && !['arrowdown', 'arrowup', 'enter'].includes(key)) return;
    if (!typing && ['j', 'k', 'arrowup', 'arrowdown'].includes(key)) {
      document.getElementById('sessions')?.focus({ preventScroll: true });
    }
    switch (key) {
      case '/': lib.sheet = 'search'; break;
      case '?': lib.sheet = 'keys'; break;
      case 'j': case 'arrowdown': lib.selectAt(lib.position + 1); break;
      case 'k': case 'arrowup': lib.selectAt(lib.position - 1); break;
      case 'enter':
        if (e.target instanceof HTMLButtonElement && !e.target.matches('.row')) return;
        lib.focusViewer(); break;
      case 'm': lib.transfer(); break;
      case 'o': if (!e.repeat) lib.open(); break;
      case 'r': lib.scan(true); break;
      case 'escape': lib.clearRange(); break;
      default: return;
    }
    e.preventDefault();
  }
</script>
<svelte:window onkeydown={keyboard} ondragend={()=>lib.drag=undefined}/>
{#if lib.status}
  <div style:--side={lib.width+"px"} class={["app",{collapsed:lib.collapsed}]}>
    <Sidebar/><Sessions/><Viewer/>
  </div>
  <div id="ghost">{#if lib.drag}<Mark id={lib.drag.agent}/><span class="clip">{title(lib.drag.title)}</span>{/if}</div>
  {#if lib.sheet}<Sheet/>{/if}
{:else}
  <div class="empty">
    <strong>msess</strong>
    {#if lib.scanning}Scanning local sessions…
    {:else}<button class="outline" onclick={()=>lib.scan()}>Retry scan</button>{/if}
  </div>
{/if}
<div class="notices" aria-live="polite">
  {#each lib.notices as n (n.id)}
    <button class={{error:n.error}} onclick={()=>lib.dismiss(n.id)}>{n.text}<X size={14}/></button>
  {/each}
</div>
