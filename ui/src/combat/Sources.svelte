<script lang="ts">
  // The sources (C-173): a row per source of the character's damage, the most first: share,
  // tries and how they came out, least, average and most, and for a spell its casts and lines,
  // mana and damage per mana. A chain's row opens to its strikes by element; an area spell's
  // shows what was seen and, apart, about what it did to the room.
  import { AREA_TITLE, elementInfo, type SourceRow } from "../lib/combat";
  import { whole } from "../lib/damage";
  import { MIN_SAMPLE, pct } from "../lib/stats";

  let {
    rows,
    total,
    onhist,
  }: {
    rows: SourceRow[];
    /** The character's damage, every source's (seen). */
    total: number;
    /** Show this source's histogram, by the combat zoom's key. */
    onhist?: (key: string) => void;
  } = $props();

  let open = $state<Record<string, boolean>>({});
  const one = (n: number | undefined) => (n === undefined ? "" : n.toFixed(1));
  const histKey = (r: SourceRow) => (r.kind === "cast" ? `cast:${r.label}` : r.kind);
  const HISTS = new Set(["swing", "backstab", "cast"]);
</script>

<section class="panel sources" aria-label="Sources">
  <header>
    <span class="title">Sources</span>
    <span class="dim">a row per swing, backstab, spell, weapon's or item's spell, weave, opening and shield; a chain is one cast, its links its lines</span>
    <span class="spacer"></span>
    <span class="mono dim">{whole(total)} seen</span>
  </header>
  {#if rows.length === 0}
    <p class="empty">Nothing counted in this window.</p>
  {:else}
    <table>
      <thead>
        <tr>
          <th class="l">Source</th>
          <th class="l">Shape</th>
          <th class="l">Share</th>
          <th>Damage</th>
          <th>Tries</th>
          <th title="Did damage, crits among them, of the tries">Hit</th>
          <th title="Critical, of the tries">Crit</th>
          <th title="Missed, of the tries; dodges among them">Miss</th>
          <th title="Casts resisted or failed, weaves resisted, of the tries">Resist</th>
          <th title="Least, average and most of a line: a hit, a cast's line, a chain's link">Least/avg/most</th>
          <th title="A spell's casts and its damage lines: a chain is one cast and a line a link">Casts/lines</th>
          <th title="A spell's damage per cast, a chain's links summed">Per cast</th>
          <th title="Mana spent on the casts">Mana</th>
          <th title="Damage per mana spent">Dmg / mana</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as r (r.key)}
          {@const canOpen = r.strikes.length > 0}
          <tr
            class:few={r.few}
            data-source={r.label}
            title={r.few ? `Fewer than ${MIN_SAMPLE} tries: too few to go by` : undefined}
          >
            <td class="l name">
              {#if canOpen}
                <button
                  class="open"
                  aria-expanded={!!open[r.key]}
                  title="Its strikes by element"
                  onclick={() => (open = { ...open, [r.key]: !open[r.key] })}>{open[r.key] ? "▾" : "▸"}</button
                >
              {/if}
              {#if onhist && HISTS.has(r.kind)}
                <button class="link" title="Show its histogram" onclick={() => onhist(histKey(r))}>{r.label}</button>
              {:else}
                {r.label}
              {/if}
            </td>
            <td class="l shape {r.shape.replace(' ', '-')}">
              {r.shape}{#if r.shape === "chain" && r.casts}&nbsp;×{((r.lines ?? 0) / r.casts).toFixed(1)}{/if}{#if r.targets !== undefined}&nbsp;· {r.targets.toFixed(1)} targets{/if}
            </td>
            <td class="l share">
              <span class="track"><span class="bar" style:width="{r.share * 100}%"></span></span>
              <span class="mono">{Math.round(r.share * 100)}%</span>
            </td>
            <td>
              {whole(r.damage)}{#if r.about !== undefined}<span class="about" title={AREA_TITLE}>about {whole(r.about)}</span>{/if}
            </td>
            <td>{whole(r.tries)}</td>
            <td>{pct(r.hits, r.tries)}</td>
            <td>{r.crits > 0 ? pct(r.crits, r.tries) : ""}</td>
            <td title={r.glances > 0 ? `${pct(r.glances, r.tries)} glanced off armour` : undefined}>
              {r.misses > 0 ? pct(r.misses, r.tries) : ""}{#if r.dodged > 0 || r.glances > 0}<span class="small"
                  >{[r.dodged > 0 && `${whole(r.dodged)} dodged`, r.glances > 0 && `${pct(r.glances, r.tries)} glanced`]
                    .filter(Boolean)
                    .join(" · ")}</span
                >{/if}
            </td>
            <td>{r.resists > 0 ? pct(r.resists, r.tries) : ""}</td>
            <td>{r.avg !== undefined ? `${r.min}/${one(r.avg)}/${r.max}` : ""}</td>
            <td>{r.casts !== undefined ? `${whole(r.casts)}/${whole(r.lines ?? 0)}` : ""}</td>
            <td>{r.perCast !== undefined ? one(r.perCast) : ""}</td>
            <td>{r.mana !== undefined ? whole(r.mana) : ""}</td>
            <td data-per-mana>{r.perMana !== undefined ? r.perMana.toFixed(2) : ""}</td>
          </tr>
          {#if canOpen && open[r.key]}
            {#each r.strikes as s (s.element)}
              {@const info = elementInfo(s.element)}
              <tr class="strike" data-strike={info.name}>
                <td class="l name"><span class="mark" style:color="var({info.token})">{info.mark}</span> {info.name}</td>
                <td class="l dim">part</td>
                <td class="l share">
                  <span class="track"><span class="bar" style:width="{s.share * 100}%" style:background="var({info.token})"></span></span>
                  <span class="mono">{Math.round(s.share * 100)}% of it</span>
                </td>
                <td>{whole(s.damage)}</td>
                <td colspan="7"></td>
                <td>{s.perCast !== undefined ? one(s.perCast) : ""}</td>
                <td colspan="2"></td>
              </tr>
            {/each}
          {/if}
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  .name {
    color: var(--text-strong);
    font-weight: 600;
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sources :global(td),
  .sources :global(th) {
    padding-left: 4px;
    padding-right: 4px;
  }
  .strike .name {
    font-weight: 400;
    color: var(--text);
    padding-left: 24px;
  }
  .shape {
    color: var(--state-mana);
  }
  .shape.area {
    color: var(--state-warning);
  }
  .shape.weapon-spell {
    color: var(--state-good);
  }
  .shape.swing,
  .shape.backstab {
    color: var(--text);
  }
  .share {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 110px;
  }
  .track {
    flex: 1;
    height: 6px;
    min-width: 50px;
    background: var(--surface-inset);
    border-radius: var(--radius-small);
    overflow: hidden;
  }
  .bar {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .few td {
    color: var(--text-dim);
  }
  .small {
    display: block;
    color: var(--text-dim);
    font-size: var(--size-small);
    line-height: 1.1;
  }
  .open {
    background: none;
    border: none;
    color: var(--text-dim);
    cursor: pointer;
    padding: 0 4px 0 0;
    font: inherit;
  }
  .mark {
    font-weight: 700;
  }
</style>
