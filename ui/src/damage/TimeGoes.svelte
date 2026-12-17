<script lang="ts">
  // Where the time goes (C-172): resting, walking, waiting, fighting, upkeep, from each
  // member's run time summed, with a sentence on what it means for the pace.
  import { duration } from "../lib/command";
  import { TIME_KINDS, type TimeGoes } from "../lib/damage";

  let { t }: { t: TimeGoes } = $props();

  const token = (k: string) => TIME_KINDS.find((x) => x.kind === k)?.token;
  const title = (k: string) => TIME_KINDS.find((x) => x.kind === k)?.title;
  const shown = $derived(t.lines.filter((l) => l.secs > 0));
</script>

<section class="panel time" aria-label="Where the time goes">
  <header>
    <span class="title">Where the time goes</span>
    <span class="spacer"></span>
    <span class="dim" title="The members' run time summed, paused and away left out, whichever fights are shown"
      >this run{t.secs > 0 ? ` · ${duration(t.secs / 60)}` : ""}</span
    >
  </header>
  {#if shown.length > 0}
    <div class="bar">
      {#each shown as l (l.kind)}
        <span style:width="{l.share * 100}%" style:background="var({token(l.kind)})" title="{l.label}: {Math.round(l.share * 100)}%"></span>
      {/each}
    </div>
    <div class="legend">
      {#each shown as l (l.kind)}
        <span title={title(l.kind)}><i style:background="var({token(l.kind)})"></i>{l.label}<b>{Math.round(l.share * 100)}%</b></span>
      {/each}
    </div>
  {/if}
  <p class="sentence">{t.sentence}</p>
</section>

<style>
  header {
    display: flex;
    gap: 8px;
    align-items: baseline;
    margin-bottom: 6px;
  }
  .title {
    font-weight: 600;
    color: var(--text-strong);
  }
  .bar {
    display: flex;
    height: 12px;
    border-radius: var(--radius-small);
    overflow: hidden;
    gap: 2px;
  }
  .legend {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 2px 16px;
    margin-top: 8px;
    font-size: var(--size-small);
  }
  .legend span {
    display: flex;
    align-items: center;
  }
  .legend b {
    margin-left: auto;
    font-weight: 400;
    font-family: var(--font-mono);
  }
  .legend i {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: 6px;
    border-radius: var(--radius-small);
  }
  .sentence {
    margin: 10px 0 0;
    line-height: 1.5;
  }
</style>
