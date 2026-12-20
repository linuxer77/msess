<script lang="ts">
  import logo from '../../assets/logo.svg';
  import { PanelLeft, Layers, LockKeyhole, Folder, RefreshCw, Settings2, Keyboard, Ban, Pin, Hash, HardDrive } from '@lucide/svelte';
  import Mark from './Mark.svelte';
  import { lib } from '../state.svelte';
  import { age, bytes } from '../format';
  let over = $state('');
  function resize(x: number) {
    lib.width = Math.max(216, Math.min(320, x));
  }
  $effect(() => {
    const date = lib.status?.scannedAt;
    if (!date) return;
    const timer = setInterval(() => lib.now = Date.now(), 60000);
    return () => clearInterval(timer);
  });
</script>

<aside class={{compact:lib.collapsed}}>
  <div class="bar brand">
    {#if !lib.collapsed}
      <img class="logo" src={logo} alt="msess" width="72" height="28">
    {/if}
    <button class="icon" title="Toggle sidebar" onclick={()=>lib.collapsed=!lib.collapsed}><PanelLeft size={17}/></button>
  </div>
  <nav aria-label="Session filters">
    <button class={{current:!lib.agent&&!lib.project&&!lib.tag&&!lib.pinned}} title="All sessions" onclick={()=>lib.filterBy()}>
      <Layers size={17}/>{#if !lib.collapsed}All sessions<span class="count">{lib.status?.sessions}</span>{/if}
    </button>
    <button class={{current:lib.pinned}} title="Pinned sessions" onclick={()=>lib.filterBy('','','',true)}>
      <Pin size={16}/>{#if !lib.collapsed}Pinned{/if}
    </button>
    {#if !lib.collapsed}<h2>Agents</h2>{/if}
    {#each lib.agents as a (a.id)}
      {const valid=$derived(lib.drag&&a.writable&&a.id!==lib.drag.agent)}
      <button class={{current:lib.agent===a.id,dim:!a.installed,valid:valid,invalid:lib.drag&&!valid,over:valid&&over===a.id}}
        title={a.name+' · '+bytes(a.bytes)+' measured'+(a.writable?'':' · Read-only')+(a.installed?'':' · CLI not installed')}
        onclick={()=>lib.filterBy(a.id)}
        ondragover={e=>{if(valid){e.preventDefault();over=a.id}}}
        ondragleave={()=>over=''}
        ondrop={e=>{e.preventDefault();over='';if(valid)lib.transfer(lib.drag,a.id);lib.drag=undefined}}>
        <Mark id={a.id}/>
        {#if !lib.collapsed}
          <span class="clip">{a.name}</span>
          {#if lib.drag&&!valid}<Ban size={13}/>
          {:else if !a.writable}<LockKeyhole size={12}/>{/if}
          {#if !a.installed}<small>not installed</small>{/if}
          <span class="count"><span class="number">{a.sessionCount}</span><span class="bytes">{bytes(a.bytes)}</span></span>
        {/if}
      </button>
    {/each}
    {#if !lib.collapsed}
      {#if lib.tags.length||lib.tag}
        <h2 class="projects">Tags</h2>
        {#each lib.tags as tag (tag.name)}
          <button class={{current:lib.tag===tag.name}} title={'#'+tag.name} onclick={()=>lib.filterBy('','',tag.name)}>
            <Hash size={14}/><span class="clip">{tag.name}</span><span class="count">{tag.count}</span>
          </button>
        {/each}
        {#if lib.tag&&!lib.tags.some(t=>t.name===lib.tag)}
          <button class="current" onclick={()=>lib.filterBy()}><Hash size={14}/><span class="clip">{lib.tag}</span><span class="count">0</span></button>
        {/if}
      {/if}
      <h2 class="projects">Projects</h2>
      {#each lib.projects as p (p.path)}
        <button class={["project",{current:lib.project===p.path}]} title={p.path+' · '+bytes(p.bytes)+' measured · '+p.agents.map(id=>lib.name(id)).join(', ')} onclick={()=>lib.filterBy('',p.path)}>
          <Folder size={15}/><span class="clip">{p.name}</span>
          <span class="marks">{#each p.agents as id}<Mark {id} size={12}/>{/each}</span>
          <span class="count"><span class="number">{p.sessionCount}</span><span class="bytes">{bytes(p.bytes)}</span></span>
        </button>
      {:else}
        <div class="muted">No projects</div>
      {/each}
    {/if}
  </nav>
  <button class="cleanup" title="Disk usage and cleanup (D)" onclick={()=>lib.cleanup=true}>
    <HardDrive size={16}/>{#if !lib.collapsed}Cleanup<span class="count">{bytes(lib.usage)}</span>{/if}
  </button>
  <footer>
    <button title="Rescan (R)" disabled={lib.scanning} onclick={()=>lib.scan(true)}>
      <RefreshCw size={14}/>{#if !lib.collapsed}
        {#if lib.scanning}Scanning…
        {:else if lib.status}
          {const elapsed=$derived(age(lib.status.scannedAt,lib.now))}
          Scanned {elapsed==='now'?'just now':elapsed+' ago'}
        {/if}
      {/if}
    </button>
    <button class="icon" title="Shortcuts (?)" onclick={()=>lib.sheet='keys'}><Keyboard size={17}/></button>
    <button class="icon" title="Settings" onclick={()=>lib.sheet='settings'}><Settings2 size={17}/></button>
  </footer>
  {#if !lib.collapsed}
    <div role="slider" aria-orientation="horizontal" tabindex="0" aria-label="Sidebar width"
      aria-valuemin="216" aria-valuemax="320" aria-valuenow={lib.width}
      onpointerdown={e=>e.currentTarget.setPointerCapture(e.pointerId)}
      onpointermove={e=>{if(e.currentTarget.hasPointerCapture(e.pointerId))resize(e.clientX)}}
      ondblclick={()=>resize(232)}
      onkeydown={e=>{
        if(e.key==='ArrowRight')resize(lib.width+8);
        if(e.key==='ArrowLeft')resize(lib.width-8);
      }}></div>
  {/if}
</aside>

<style>
  [role=slider]{position:absolute;inset:0 -3px 0 auto;z-index:1;width:6px;cursor:col-resize;touch-action:none}
  [role=slider]:hover{border-right:1px solid var(--g6)}
  @media(max-width:1030px){[role=slider]{display:none}}
  aside{position:relative;display:flex;flex-direction:column;background:var(--g1);border-right:1px solid var(--g3)}
  .brand{font-size:21px;letter-spacing:-1px;font-weight:690;gap:9px;padding:0 14px 0 19px}
  .brand button{margin-left:auto}
  .logo{display:block;height:28px;width:auto}
  nav{overflow:auto;flex:1;padding:12px 10px 14px}
  h2{margin:22px 10px 10px}
  h2.projects{border-top:1px solid var(--g3);padding-top:21px;margin-top:18px}
  nav button{width:100%;height:35px;gap:8px;justify-content:start;padding:0 10px;color:var(--g8);margin-bottom:1px}
  nav button :global(svg){pointer-events:none}
  nav button :global(>svg:first-child){width:18px}
  nav .current{background:var(--g3);color:white}
  .count{margin-left:auto;color:var(--g6);font:12px var(--mono)}
  .bytes{display:none}
  nav button:is(:hover,:focus-visible) :is(.number,.marks){display:none}
  nav button:is(:hover,:focus-visible) .bytes{display:inline}
  .current .count{color:white}
  .dim{color:var(--g6);padding-right:6px}
  .dim small{flex-shrink:1;min-width:0;overflow:hidden;text-overflow:ellipsis}
  small{font-size:10px;letter-spacing:-.2px;margin-left:-5px}
  .valid{outline:1px dashed var(--g6);outline-offset:-2px;color:white}
  .invalid{opacity:.36;cursor:no-drop}
  .over,.over .count{background:white;color:black}
  nav .project{height:32px;font-weight:430}
  .project .count{margin-left:0;min-width:16px;text-align:right}
  .project:is(:hover,:focus-visible) .count{margin-left:auto}
  .project :global(svg),.marks{color:var(--g6)}
  .marks{display:flex;gap:4px;margin-left:auto;min-width:0;max-width:40%;overflow:hidden}
  .cleanup{border-top:1px solid var(--g3);border-radius:0;height:44px;padding:0 20px;color:var(--g8);gap:10px;flex-shrink:0}
  .compact .cleanup{padding:0}
  footer{display:flex;align-items:center;border-top:1px solid var(--g3);min-height:48px;padding:0 12px;gap:2px}
  footer button:first-child{font-size:11.5px;color:var(--g7);margin-right:auto;padding:0 6px}
  .compact :is(.brand,footer){padding:0;justify-content:center}
  .compact .brand button,.compact footer button{margin:0}
  .compact nav{padding:10px 6px}
  .compact nav button{justify-content:center;padding:0}
  .compact footer{flex-direction:column;padding:6px 0}
  nav .muted{padding:10px}
</style>
