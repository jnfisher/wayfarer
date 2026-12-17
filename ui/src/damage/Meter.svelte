<script lang="ts">
  // The party meter (C-172): a bar per member split by source kind, its damage per unit, its
  // share and what it took per unit; the party's total above. Over the rounds in a fight only.
  import { ABOUT_TITLE, SOURCE_KINDS, unitShort, whole, type Meter, type Units } from "../lib/damage";

  let { m, units, span }: { m: Meter; units: Units; span: string } = $props();

  const kind = (k: string) => SOURCE_KINDS.find((s) => s.kind === k);
  const u = $derived(unitShort(units));
</script>

<section class="panel meter" aria-label="Party meter">
  <header>
    <span class="title">Party meter</span>
    <span class="dim" title="Counted over the rounds in a fight only: the time between fights is in Where the time goes"
      >in combat only · {span}</span
    >
    <span class="spacer"></span>
    <b class="total">{whole(m.total)}</b>
    <span class="dim">party damage / {units}</span>
    {#if m.about !== undefined}
      <span class="about" title={ABOUT_TITLE}>about {whole(m.about)}</span>
    {/if}
  </header>
  {#each m.rows as r (r.member)}
    <div class="row">
      <span class="name">{r.name}</span>
      <span class="track" title="{whole(r.damage)} damage over {m.rounds} rounds">
        <span class="bar" style:width="{r.width * 100}%">
          {#each r.segments as s (s.kind)}
            <span
              class="seg"
              style:width="{s.share * 100}%"
              style:background="var({kind(s.kind)?.token})"
              title="{kind(s.kind)?.label}: {whole(s.damage)} ({Math.round(s.share * 100)}%)"
            ></span>
          {/each}
        </span>
      </span>
      <span class="num">
        {whole(r.per)}{#if r.about !== undefined}<span class="about" title={ABOUT_TITLE}>about {whole(r.about)}</span>{/if}
      </span>
      <span class="pct">{Math.round(r.share * 100)}%</span>
      <span class="taken" title="Damage taken per {units === 'round' ? 'round' : 'second'}">{whole(r.taken)} taken</span>
    </div>
  {:else}
    <p class="empty">No fights yet.</p>
  {/each}
  <footer>
    <span class="legend">
      {#each SOURCE_KINDS.filter((k) => m.kinds.includes(k.kind)) as k (k.kind)}
        <span title={k.title}><i style:background="var({k.token})"></i>{k.label}</span>
      {/each}
    </span>
    <span class="dim">right column: damage taken per {u === "rd" ? "round" : "second"}</span>
  </footer>
</section>

<style>
  .meter {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin-bottom: 4px;
    white-space: nowrap;
  }
  header .dim {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .title {
    font-weight: 600;
    color: var(--text-strong);
  }
  .total {
    font-family: var(--font-mono);
    font-size: 20px;
    color: var(--text-strong);
  }
  .row {
    display: grid;
    grid-template-columns: 96px 1fr 120px 36px 76px;
    align-items: center;
    gap: 8px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-strong);
  }
  .track {
    height: 12px;
    background: var(--surface-inset);
    border-radius: var(--radius-small);
    overflow: hidden;
  }
  .bar {
    display: flex;
    height: 100%;
  }
  .seg {
    height: 100%;
  }
  .num,
  .pct,
  .taken {
    font-family: var(--font-mono);
    text-align: right;
    white-space: nowrap;
  }
  .num {
    color: var(--text-strong);
  }
  .pct {
    color: var(--text-dim);
  }
  .taken {
    color: var(--state-warning);
    font-size: var(--size-small);
  }
  .about {
    margin-left: 4px;
    white-space: nowrap;
    color: var(--text-dim);
    font-size: var(--size-small);
    text-decoration: underline dotted;
  }
  footer {
    margin-top: 6px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: var(--size-small);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
  }
  .legend i {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: 4px;
    border-radius: var(--radius-small);
  }
</style>
