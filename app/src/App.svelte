<script lang="ts">
  import { onMount } from 'svelte';
  import { X } from '@lucide/svelte';
  import Cleanup from './lib/components/Cleanup.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import Sessions from './lib/components/Sessions.svelte';
  import Viewer from './lib/components/Viewer.svelte';
  import Sheet from './lib/components/Sheet.svelte';
  import Mark from './lib/components/Mark.svelte';
  import { lib } from './lib/state.svelte';
  import { api, onLibraryChanged, onTitlesUpdated } from './lib/api';
  import logo from './assets/logo.svg';
  import { title } from './lib/format';

  onMount(() => {
    lib.scan();
    const unlisten = onTitlesUpdated(() => lib.refreshTitles());
    const unlistenLibrary = onLibraryChanged(() => lib.refreshLibrary());
    api.getSettings().then(settings => lib.settings = settings).catch(e => lib.notify(e));
    return () => { unlisten.then(stop => stop()); unlistenLibrary.then(stop => stop()); };
  });
  function keyboard(e: KeyboardEvent) {
    if (!lib.status || lib.sheet || e.defaultPrevented || e.altKey) return;
    const key = e.key.toLowerCase();
    if (e.target instanceof HTMLSelectElement) return;
    const typing = e.target instanceof HTMLInputElement && e.target.type !== 'checkbox';
    if (!typing && !e.metaKey && !e.ctrlKey) {
      if (key === 's') {
        document.querySelector<HTMLSelectElement>(lib.cleanup ? '.storage select' : '.app select')?.focus();
        e.preventDefault(); return;
      }
      if (key === 'd' || (lib.cleanup && key === 'escape')) {
        if (!e.repeat) lib.cleanup = !lib.cleanup;
        e.preventDefault(); return;
      }
    }
    if (lib.cleanup && key !== '?') return;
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
      case 'p': if (!e.repeat) lib.pin(); break;
      case 'e': lib.edit(); break;
      case 'delete': if (!e.repeat) lib.confirmDelete(); break;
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
  <div inert={lib.cleanup} style:--side={lib.width+"px"} class={["app",{collapsed:lib.collapsed}]}>
    <Sidebar/><Sessions/><Viewer/>
  </div>
  {#if lib.cleanup}<Cleanup/>{/if}
  <div id="ghost">{#if lib.drag}<Mark id={lib.drag.agent}/><span class="clip">{title(lib.drag.title)}</span>{/if}</div>
  {#if lib.sheet}<Sheet/>{/if}
{:else}
  <div class="empty">
    <img class="logo" src={logo} alt="msess" width="220" height="86">
    {#if lib.scanning}Scanning local sessions…
    {:else}<button class="outline" onclick={()=>lib.scan()}>Retry scan</button>{/if}
  </div>
{/if}
<div class="notices" aria-live="polite">
  {#each lib.notices as n (n.id)}
    <button class={{error:n.error}} onclick={()=>lib.dismiss(n.id)}>{n.text}<X size={14}/></button>
  {/each}
</div>
