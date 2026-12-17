<script lang="ts">
  // A histogram (C-173), the combat zoom's (C-125): damage a round, every hit, each attack's
  // hits, the blows taken, picked from a list; about 24 bars of a round width, with how many
  // in all and the median.
  import { bin, histChoices, histKey, median } from "../lib/combat-zoom";
  import { count } from "../lib/stats";
  import type { HistRow } from "../proto";

  let { hists, chosen = $bindable() }: { hists: HistRow[]; chosen: string | undefined } = $props();

  const choices = $derived(histChoices(hists));
  const key = $derived(chosen && choices.some((c) => c.key === chosen) ? chosen : choices[0]?.key);
  const hist = $derived(hists.find((h) => histKey(h) === key));
  const bars = $derived(hist ? bin(hist.values) : []);
  const top = $derived(Math.max(1, ...bars.map((b) => b.n)));
  const total = $derived(hist ? hist.values.reduce((s, [, n]) => s + n, 0) : 0);
  const mid = $derived(hist ? median(hist.values) : undefined);
</script>

<section class="panel hist" aria-label="Histogram">
  <header>
    <span class="title">Histogram</span>
    {#if choices.length > 0}
      <select aria-label="Histogram" value={key} onchange={(e) => (chosen = e.currentTarget.value)}>
        {#each choices as c (c.key)}
          <option value={c.key}>{c.label}</option>
        {/each}
      </select>
    {/if}
    <span class="spacer"></span>
    {#if hist}<span class="mono dim">{count(total)} in all{mid !== undefined ? ` · median ${mid}` : ""}</span>{/if}
  </header>
  {#if bars.length === 0}
    <p class="empty">Nothing counted in this window.</p>
  {:else}
    <div class="bars" data-hist={key}>
      {#each bars as b (b.lo)}
        <div class="col" title="{b.lo}-{b.hi}: {count(b.n)}">
          <span class="well"><span class="fill" style:height="{(b.n / top) * 100}%"></span></span>
          <span class="lo">{b.lo}</span>
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  select {
    font: inherit;
    color: var(--text);
    background: var(--surface-raised);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    padding: 1px 4px;
  }
  .bars {
    display: flex;
    align-items: stretch;
    gap: 2px;
    height: 130px;
  }
  .col {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .well {
    flex: 1;
    display: flex;
    align-items: flex-end;
  }
  .fill {
    display: block;
    width: 100%;
    background: var(--accent);
  }
  .lo {
    font-size: 10px;
    line-height: 12px;
    text-align: center;
    color: var(--text-dim);
    font-family: var(--font-mono);
    overflow: hidden;
  }
</style>
