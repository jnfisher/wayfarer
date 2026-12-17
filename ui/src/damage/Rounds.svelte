<script lang="ts">
  // Rounds to clear a room (C-172): the share of fights that took one round, two, three to
  // five, six or more.
  import { roundsLines, type FightsMessage } from "../lib/damage";

  let { f, window }: { f: FightsMessage; window: string } = $props();

  const lines = $derived(roundsLines(f.rounds));
  const TOKENS = ["--state-good", "--state-mana", "--game-lightmagenta", "--state-warning"];
</script>

<section class="panel rounds" aria-label="Rounds to clear a room">
  <header>
    <span class="title">Rounds to clear a room</span>
    <span class="spacer"></span>
    <span class="dim">{window} · {f.fights} fight{f.fights === 1 ? "" : "s"}</span>
  </header>
  {#each lines as l, i (l.label)}
    <div class="row">
      <span>{l.label}</span>
      <span class="track"><span class="bar" style:width="{l.share * 100}%" style:background="var({TOKENS[i % 4]})"></span></span>
      <span class="num">{l.fights} · {Math.round(l.share * 100)}%</span>
    </div>
  {/each}
</section>

<style>
  header {
    display: flex;
    gap: 8px;
    align-items: baseline;
    margin-bottom: 6px;
    white-space: nowrap;
  }
  .title {
    font-weight: 600;
    color: var(--text-strong);
  }
  .row {
    display: grid;
    grid-template-columns: 60px 1fr 80px;
    align-items: center;
    gap: 8px;
    padding: 2px 0;
  }
  .track {
    height: 10px;
    background: var(--surface-inset);
    border-radius: var(--radius-small);
    overflow: hidden;
  }
  .bar {
    display: block;
    height: 100%;
  }
  .num {
    font-family: var(--font-mono);
    text-align: right;
    white-space: nowrap;
  }
</style>
