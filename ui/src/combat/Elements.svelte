<script lang="ts">
  // By element (C-173): the character's damage by element as one bar and a legend, in the
  // theme's element colours; blows are physical, shields, weaves and spells with no element
  // are "no element".
  import type { ElementTotal } from "../lib/combat";
  import { whole } from "../lib/damage";

  let { totals }: { totals: ElementTotal[] } = $props();
</script>

<section class="panel elements" aria-label="By element">
  <header>
    <span class="title">By element</span>
    <span class="spacer"></span>
    <span class="dim">a chain's strikes each under their own</span>
  </header>
  {#if totals.length === 0}
    <p class="empty">Nothing counted in this window.</p>
  {:else}
    <div class="bar" aria-hidden="true">
      {#each totals as t (t.key)}
        <span style:width="{t.share * 100}%" style:background="var({t.token})" title="{t.label} {Math.round(t.share * 100)}%"></span>
      {/each}
    </div>
    <div class="legend">
      {#each totals as t (t.key)}
        <span data-element={t.label}>
          <i style:background="var({t.token})"></i>{t.label}
          <b class="mono">{Math.round(t.share * 100)}%</b>
          <span class="mono dim">{whole(t.damage)}</span>
        </span>
      {/each}
    </div>
  {/if}
</section>

<style>
  .bar {
    display: flex;
    height: 12px;
    border-radius: var(--radius-small);
    overflow: hidden;
    background: var(--surface-inset);
    margin-bottom: 8px;
  }
  .bar span {
    height: 100%;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
  }
  .legend i {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: 5px;
    border-radius: var(--radius-small);
  }
  .legend b {
    color: var(--text-strong);
    margin-left: 4px;
  }
</style>
