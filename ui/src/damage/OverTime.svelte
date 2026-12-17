<script lang="ts">
  // Damage per round over time (C-172): stacked by member in one-minute steps (longer for a
  // long window), with a dashed line where the party moved to another area and where someone
  // fled or died. Plain SVG in the theme's tokens.
  import { clock, MEMBER_TOKENS, stackPaths, whole, xOf, type TimeSeries, type Units } from "../lib/damage";

  let { s, units }: { s: TimeSeries; units: Units } = $props();

  const W = 600;
  const H = 180;
  const PAD_L = 40;
  const PAD_B = 18;
  const PAD_T = 18;
  const plotW = W - PAD_L - 8;
  const plotH = H - PAD_B - PAD_T;
  /** A tick step of 1, 2, 2.5 or 5 times a power of ten, about a third of the highest total. */
  const step = $derived.by(() => {
    if (s.max <= 0) return 0;
    const raw = s.max / 3;
    const mag = 10 ** Math.floor(Math.log10(raw));
    return [1, 2, 2.5, 5, 10].map((k) => k * mag).find((v) => v >= raw) ?? raw;
  });
  /** The axis's top: the first tick above the highest total, with room for it. */
  const top = $derived(step > 0 ? Math.ceil((s.max * 1.05) / step) * step : 0);
  const paths = $derived(stackPaths(s, plotW, plotH, top));
  const ticks = $derived(step > 0 ? Array.from({ length: Math.round(top / step) + 1 }, (_, i) => i * step) : []);
  const times = $derived(
    s.points.length > 1 ? [s.from, (s.from + s.to) / 2, s.to] : s.points.length === 1 ? [s.points[0].at] : [],
  );
  const hm = (at: number) => clock(new Date(at).toISOString()).slice(0, 5);
</script>

<section class="panel over" aria-label="Damage per round over time">
  <header>
    <span class="title">Damage per {units} over time</span>
    <span class="dim">stacked by character, {s.step === 1 ? "1-minute" : `${s.step}-minute`} steps</span>
  </header>
  {#if s.points.length === 0}
    <p class="empty">No fights yet.</p>
  {:else}
    <svg viewBox="0 0 {W} {H}" role="img" aria-label="Damage per {units}, stacked by character">
      <g transform="translate({PAD_L},{PAD_T})">
        {#each ticks as t (t)}
          <line class="grid" x1="0" x2={plotW} y1={plotH - (t / top) * plotH} y2={plotH - (t / top) * plotH} />
          <text class="axis" x="-6" y={plotH - (t / top) * plotH + 4} text-anchor="end">{whole(t)}</text>
        {/each}
        {#each paths as d, j (j)}
          {#if d}
            <path {d} style:fill="var({MEMBER_TOKENS[j % MEMBER_TOKENS.length]})" class="band">
              <title>{s.members[j]}</title>
            </path>
          {/if}
        {/each}
        {#each s.marks as m, i (i)}
          {@const x = xOf(s, m.at, plotW)}
          <line class="mark {m.kind}" x1={x} x2={x} y1="-4" y2={plotH} />
          <text class="mlabel {m.kind}" x={x + 4} y={i % 2 ? 8 : -6}>{m.label}</text>
        {/each}
        {#each times as t, i (i)}
          <text class="axis" x={xOf(s, t, plotW)} y={plotH + 14} text-anchor={i === 0 ? "start" : i === times.length - 1 && times.length > 1 ? "end" : "middle"}
            >{hm(t)}</text
          >
        {/each}
      </g>
    </svg>
    <div class="legend">
      {#each s.members as name, j (j)}
        <span><i style:background="var({MEMBER_TOKENS[j % MEMBER_TOKENS.length]})"></i>{name}</span>
      {/each}
    </div>
  {/if}
</section>

<style>
  .over {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  header {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .title {
    font-weight: 600;
    color: var(--text-strong);
  }
  svg {
    width: 100%;
    flex: 1;
    min-height: 140px;
  }
  .band {
    opacity: 0.85;
  }
  .grid {
    stroke: var(--line);
    stroke-width: 1;
  }
  .axis {
    fill: var(--text-dim);
    font-family: var(--font-mono);
    font-size: 10px;
  }
  .mark {
    stroke: var(--text-dim);
    stroke-dasharray: 3 3;
  }
  .mark.fled {
    stroke: var(--state-warning);
  }
  .mark.died {
    stroke: var(--state-danger);
  }
  .mlabel {
    fill: var(--text);
    font-size: 10px;
  }
  .mlabel.fled {
    fill: var(--state-warning);
  }
  .mlabel.died {
    fill: var(--state-danger);
  }
  .legend {
    display: flex;
    gap: 12px;
    font-size: var(--size-small);
  }
  .legend i {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: 4px;
    border-radius: var(--radius-small);
  }
</style>
