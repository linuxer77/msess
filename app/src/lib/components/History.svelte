<script lang="ts" module>
  import { FIT_PRESETS as PRESET_VALUES, type FitOptions as Fit } from '../types';
  const STORE = 'msess.fit';
  /** The last-used options (Balanced on first run). */
  export function remembered(): Fit {
    try {
      const saved = JSON.parse(localStorage.getItem(STORE) ?? 'null');
      if (saved && typeof saved === 'object') return { ...PRESET_VALUES.balanced, ...saved };
    } catch { /* fall through */ }
    return { ...PRESET_VALUES.balanced };
  }
  export function remember(fit: Fit) {
    try { localStorage.setItem(STORE, JSON.stringify(fit)); } catch { /* private mode */ }
  }
</script>

<script lang="ts">
  import { ChevronRight } from '@lucide/svelte';
  import { api, errorMessage } from '../api';
  import { compact } from '../format';
  import { FIT_PRESETS, type FitOptions, type TargetModel, type TransferEstimate } from '../types';

  type Preset = keyof typeof FIT_PRESETS;
  const PRESETS: Preset[] = ['lean', 'balanced', 'full'];
  const NAMES: Record<Preset, string> = { lean: 'Lean', balanced: 'Balanced', full: 'Full' };
  const ABOUT: Record<Preset, string> = {
    lean: 'The conversation plus a one-line note per tool action. No tool output or images; the agent re-reads files when it needs them.',
    balanced: 'Recent work in full: the last 12 tool results, older output cut to its first 600 characters, the last 2 images.',
    full: 'Everything, including history the agent had already compacted. Can use a large share of the quota.',
  };
  let { key, range, target, fit = $bindable() }: { key: string; range: [number, number] | null; target: string; fit: FitOptions } = $props();
  /** Free-tier models refuse long requests; OpenCode's answered 17k tokens and refused ~100k. */
  const FREE_TIER_TOKENS = 25_000;

  let open = $state(false), estimate = $state<TransferEstimate>(), pending = $state(true), error = $state('');
  const preset = $derived(PRESETS.find(p => same(FIT_PRESETS[p], fit)));
  const share = $derived(estimate && estimate.sourceTokens ? Math.max(1, Math.round(estimate.tokens / estimate.sourceTokens * 100)) : undefined);

  function same(a: FitOptions, b: FitOptions) {
    return (Object.keys(a) as (keyof FitOptions)[]).every(k => a[k] === b[k]);
  }
  function choose(p: Preset) { fit = { ...FIT_PRESETS[p] }; }
  function count(value: string) {
    const n = Number.parseInt(value, 10);
    return value.trim() === '' || Number.isNaN(n) ? null : Math.max(0, n);
  }

  // A free target model starts on Lean. That choice isn't remembered, so the
  // next move to a paid agent still opens on the user's own preset.
  let model = $state<TargetModel | null>(null), auto = false, leaned = false;
  $effect(() => {
    const t = target;
    model = null;
    api.targetModel(t).then(m => {
      if (t !== target) return;
      model = m;
      if (m?.free && !fit.toolNotes) { auto = leaned = true; fit = { ...FIT_PRESETS.lean }; }
      else if (!m?.free && leaned) { leaned = false; auto = true; fit = remembered(); }
    }).catch(() => { /* unknown model: no warning */ });
  });
  const tooLong = $derived(!!model?.free && !!estimate && estimate.tokens > FREE_TIER_TOKENS);

  // Remember the choice; re-estimate when it or the range changes.
  $effect(() => {
    const snapshot = { ...fit }, k = key, r = range ? [...range] as [number, number] : null;
    if (auto) auto = false; else remember(snapshot);
    pending = true;
    const timer = setTimeout(async () => {
      try { estimate = await api.estimateTransfer(k, r, snapshot); error = ''; }
      catch (e) { error = errorMessage(e); }
      finally { pending = false; }
    }, 250);
    return () => clearTimeout(timer);
  });
</script>

<section class="history" aria-label="History to carry">
  <div class="head">
    <span class="label">History to carry</span>
    <span class={['estimate', { pending }]} aria-live="polite" title="Approximate tokens the other agent reads on its first message, and the share of the whole session">
      {#if estimate}≈{compact(estimate.tokens)} tokens{share !== undefined ? ` · ${share}% of session` : ''}{:else}Estimating…{/if}
    </span>
  </div>
  <input type="range" min="0" max="2" step="1" aria-label="History preset"
    aria-valuetext={preset ? NAMES[preset] : 'Custom'} class={{ custom: !preset }}
    value={preset ? PRESETS.indexOf(preset) : 1}
    oninput={e => choose(PRESETS[Number(e.currentTarget.value)])}/>
  <div class="stops">
    {#each PRESETS as p}<button type="button" aria-pressed={preset === p} onclick={() => choose(p)}>{NAMES[p]}</button>{/each}
  </div>
  <p class="about">{preset ? ABOUT[preset] : 'Custom: your own mix below.'}</p>
  {#if model?.free}
    <p class={['free', { warn: tooLong }]} role={tooLong ? 'alert' : undefined}>
      {#if tooLong}
        This continues on <b>{model.model}</b>, a free model. Free tiers refuse requests this long, and the whole history is resent with every message. Use Lean, or switch to a paid model in the agent first.
      {:else}
        Lean picked because this continues on <b>{model.model}</b>, a free model: free tiers refuse long histories.
      {/if}
    </p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>
  {:else if estimate}
    <p class={['counts', { pending }]}>{estimate.messages} messages · {estimate.toolCalls} tool calls · {estimate.images} images</p>
  {/if}

  <button type="button" class="toggle" aria-expanded={open} onclick={() => open = !open}>
    <ChevronRight size={13}/>Customize{#if !preset}<span>Custom</span>{/if}
  </button>
  {#if open}
    <div class="fields">
      <label>
        <span title="Tool results, counted from the most recent, kept in full">Full results</span>
        <input type="number" min="0" placeholder="all" disabled={fit.toolNotes}
          value={fit.recentResults ?? ''} oninput={e => fit = { ...fit, recentResults: count(e.currentTarget.value) }}/>
      </label>
      <label>
        <span title="Characters kept of each older tool result">Older, chars</span>
        <input type="number" min="0" step="100" placeholder="all" disabled={fit.toolNotes}
          value={fit.olderChars ?? ''} oninput={e => fit = { ...fit, olderChars: count(e.currentTarget.value) }}/>
      </label>
      <label>
        <span>Images</span>
        <input type="number" min="0" placeholder="all"
          value={fit.images ?? ''} oninput={e => fit = { ...fit, images: count(e.currentTarget.value) }}/>
      </label>
      <p class="hint">Full results: the most recent tool outputs kept whole. Empty means all.</p>
      <label class="check">
        <input type="checkbox" checked={fit.toolNotes} onchange={e => fit = { ...fit, toolNotes: e.currentTarget.checked }}/>
        Tool calls as one-line notes{#if fit.toolNotes}<em>result fields don't apply</em>{/if}
      </label>
      <label class="check">
        <input type="checkbox" checked={fit.fromCompaction} disabled={!!range}
          onchange={e => fit = { ...fit, fromCompaction: e.currentTarget.checked }}/>
        Start from the last compaction summary{#if range}<em>not with a message range</em>{/if}
      </label>
    </div>
  {/if}
</section>

<style>
  section{margin-top:18px;border-top:1px solid var(--g3);padding-top:14px}
  .head{display:flex;justify-content:space-between;align-items:baseline;gap:12px}
  .label{color:var(--g7);font-size:12px;text-transform:uppercase;letter-spacing:.06em;white-space:nowrap}
  .estimate{font:13px var(--mono);white-space:nowrap}
  .pending{opacity:.45;transition:opacity 120ms}
  input[type=range]{width:100%;margin:12px 0 0;appearance:none;-webkit-appearance:none;height:18px;background:transparent;cursor:pointer}
  input[type=range]::-webkit-slider-runnable-track{height:1px;background:var(--g5)}
  input[type=range]::-moz-range-track{height:1px;background:var(--g5)}
  input[type=range]::-webkit-slider-thumb{-webkit-appearance:none;width:12px;height:12px;margin-top:-6px;background:white;border:0;border-radius:2px}
  input[type=range]::-moz-range-thumb{width:12px;height:12px;background:white;border:0;border-radius:2px}
  input[type=range].custom::-webkit-slider-thumb{background:var(--g1);outline:1px solid var(--g6)}
  input[type=range].custom::-moz-range-thumb{background:var(--g1);outline:1px solid var(--g6)}
  input[type=range]:focus-visible{outline:1px solid var(--g6);outline-offset:4px}
  .stops{display:flex;justify-content:space-between;margin-top:2px}
  .stops button{font-size:12px;color:var(--g6);padding:2px 0}
  .stops button[aria-pressed=true]{color:white}
  .about{font-size:12px;line-height:1.5;color:var(--g7);margin-top:8px;min-height:36px}
  .counts{font:12px var(--mono);color:var(--g6);margin-top:6px}
  .free{font-size:12px;line-height:1.5;color:var(--g7);margin-top:6px;padding:7px 9px;border:1px solid var(--g3);border-radius:3px}
  .free b{font:500 12px var(--mono);color:var(--g8)}
  .free.warn{color:white;border-color:var(--g6)}
  .error{font-size:12px;margin-top:6px}
  .toggle{display:flex;align-items:center;gap:5px;margin-top:10px;font-size:12px;color:var(--g7)}
  .toggle :global(svg){transition:transform 120ms}
  .toggle[aria-expanded=true] :global(svg){transform:rotate(90deg)}
  .toggle span{margin-left:6px;font:11px var(--mono);border:1px solid var(--g4);padding:0 5px;border-radius:2px}
  .fields{display:grid;grid-template-columns:repeat(3,1fr);gap:10px;margin-top:10px;align-items:end}
  .fields label:not(.check){display:flex;flex-direction:column;gap:5px;margin:0;font-size:11px;color:var(--g6)}
  .fields input[type=number]{width:100%;margin:0;padding:6px 8px;font:12px var(--mono);background:black;border:1px solid var(--g4);border-radius:3px;user-select:text;-webkit-user-select:text}
  .fields input[type=number]:disabled{opacity:.4}
  .hint{grid-column:1/-1;font-size:11px;color:var(--g5);margin-top:-4px}
  .check{grid-column:1/-1;display:flex;align-items:baseline;gap:8px;margin:0;font-size:12px}
  .check em{font-style:normal;color:var(--g5);margin-left:auto;font-size:11px}
</style>
