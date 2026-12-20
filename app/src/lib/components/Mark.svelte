<script lang="ts">
  let { id: source, size = 18 }: { id: string; size?: number; } = $props();
  // `claude_code:claude2` → the Claude mark plus an account badge.
  const id = $derived(source.split(':')[0]);
  const account = $derived(source.split(':')[1] ?? '');
  const badge = $derived(account ? (/\d$/.test(account) ? account.slice(-1) : account[0].toUpperCase()) : '');
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if id==='claude_code'}
    {#each Array(12) as _,i}
      <path d="M12 2v10" transform={'rotate('+i*30+' 12 12)'} stroke-width={i%3===0?2.9:2.3}/>
    {/each}
  {:else if id==='codex'}
    <path d="M12 1.5 21.5 7v10L12 22.5 2.5 17V7Z" />
    <path d="m7.5 9 3 3-3 3m5 0h4"/>
  {:else if id==='opencode'}
    <path d="M3 2h18v20H3zM8 7v10h8V7z" stroke="none" fill="currentColor" fill-rule="evenodd"/>
    <path d="M8 7h8v5H8z" fill="currentColor" opacity=".45" stroke="none"/>
  {:else if id==='antigravity'}
    <path d="M1 19C7 18 7 5 12 5s5 13 11 14c-6 1-8-7-11-7s-5 8-11 7Z" fill="currentColor" stroke-width="1.2"/>
  {:else if id==='cursor'}
    <path d="M12 1 22 7v11l-10 5-10-5V7Z" stroke-width="1.5"/>
    <path d="M2 7h20L12 23V12Z" stroke="none" fill="currentColor"/>
  {:else if id==='grok'}
    <path d="M14 3a9 9 0 1 0 7 8M2 22 22 2M9 13l13-11-10 13"/>
  {:else}
    <text x="12" y="18" fill="currentColor" stroke="none" text-anchor="middle" font-size="17" font-weight="650">{id.slice(0,2).toUpperCase()}</text>
  {/if}
  {#if badge}
    <rect x="13" y="13" width="11" height="11" fill="var(--bg, #000)" stroke="currentColor" stroke-width="1.5"/>
    <text x="18.5" y="22.2" fill="currentColor" stroke="none" text-anchor="middle" font-size="9.5" font-weight="700" font-family="var(--mono, monospace)">{badge}</text>
  {/if}
</svg>
