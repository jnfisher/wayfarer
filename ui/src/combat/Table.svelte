<script lang="ts">
  // The MegaMud table (C-173), as today's stats tab has it (C-050): the swings, accuracy and
  // crit rate, then miss, hit, crit, bs, cast, glance and round with their counts, shares,
  // min-max and averages (opening and weave on a 1.20 server), and the kills, flees and the
  // monsters never woven into.
  import { combatLines, combatSummary, count, perCent } from "../lib/stats";
  import type { CombatStats } from "../proto";

  let { c }: { c: CombatStats } = $props();

  const lines = $derived(combatLines(c));
</script>

<section class="panel table" aria-label="MegaMud table">
  <header>
    <span class="title">Combat tab</span>
    <span class="dim">as MegaMud counts it</span>
  </header>
  <div class="summary mono">
    {count(c.swings)} swings · {perCent(c.accuracy_per_mille)} accuracy · {perCent(c.crit_rate_per_mille)} crits
  </div>
  <table>
    <thead>
      <tr><th class="l"></th><th>n</th><th>%</th><th>min-max</th><th>avg</th><th class="l"></th></tr>
    </thead>
    <tbody>
      {#each lines as l (l.label)}
        <tr data-kind={l.label}>
          <td class="l">{l.label}</td>
          <td>{l.count}</td>
          <td>{l.share}</td>
          <td>{l.range}</td>
          <td>{l.avg}</td>
          <td class="l dim">{l.note}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <div class="foot" data-summary>{combatSummary(c)}</div>
</section>

<style>
  .summary {
    margin-bottom: 4px;
  }
  .foot {
    margin-top: 6px;
    font-size: var(--size-small);
    color: var(--text-dim);
  }
</style>
