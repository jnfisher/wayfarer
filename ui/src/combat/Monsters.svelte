<script lang="ts">
  // Each monster (C-173): fights, kills, rounds to kill, damage dealt and taken, and the
  // elements that hurt it most and least against the character's own mix, where there is
  // enough to say. A row opens to the combat zoom's numbers for it and its damage by element.
  import { elementInfo, ratioText, type MonsterRow } from "../lib/combat";
  import { whole } from "../lib/damage";
  import { MIN_SAMPLE } from "../lib/stats";

  let { rows, fightsTitle }: { rows: MonsterRow[]; fightsTitle: string } = $props();

  let open = $state<Record<string, boolean>>({});
  const RATIO_TITLE =
    "An element's share of the damage to this monster over its share of the character's spell damage everywhere: above 1 it hurt this monster more than usual, below less (a resistance shows here)";
</script>

<section class="panel monsters" aria-label="Monsters">
  <header>
    <span class="title">Monsters</span>
    <span class="spacer"></span>
    <span class="dim">the most rounds first</span>
  </header>
  {#if rows.length === 0}
    <p class="empty">No monsters fought in this window.</p>
  {:else}
    <table>
      <thead>
        <tr>
          <th class="l">Monster</th>
          <th title={fightsTitle}>Fights</th>
          <th>Kills</th>
          <th title="Rounds a kill">Rnd / kill</th>
          <th title="The character's damage to it">Dealt</th>
          <th title="Its damage to the character, blows and spells">Taken</th>
          <th class="l" title={RATIO_TITLE}>Elements</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as m (m.name)}
          <tr class:few={m.few} data-foe={m.name} title={m.few ? `Fewer than ${MIN_SAMPLE} rounds: too few to go by` : undefined}>
            <td class="l name">
              <button class="open" aria-expanded={!!open[m.name]} onclick={() => (open = { ...open, [m.name]: !open[m.name] })}
                >{open[m.name] ? "▾" : "▸"}</button
              >{m.name}
            </td>
            <td>{m.fights}</td>
            <td>{m.kills}</td>
            <td>{m.roundsPerKill}</td>
            <td>{whole(m.dealt)}</td>
            <td>{whole(m.taken)}</td>
            <td class="l ratio" title={RATIO_TITLE}>
              {#if m.most && m.least}
                <span style:color="var({m.most.token})">{ratioText(m.most)}</span>
                <span class="dim">·</span>
                <span style:color="var({m.least.token})">{ratioText(m.least)}</span>
              {/if}
            </td>
          </tr>
          {#if open[m.name]}
            <tr class="detail" data-foe-detail={m.name}>
              <td colspan="7" class="l">
                <div class="numbers mono">
                  <span title="The character's damage a round">{m.dealtPerRound || "–"} dealt / rd</span>
                  <span title="Its damage to the character a round">{m.takenPerRound || "–"} taken / rd</span>
                  <span title="The share of its blows that hit the character">{m.hitsYou || "–"} of its blows hit</span>
                  <span>{m.expPerKill || "–"} exp / kill</span>
                </div>
                {#if m.elements.length > 0}
                  <div class="bar" aria-hidden="true">
                    {#each m.elements as e (e.element)}
                      <span style:width="{e.share * 100}%" style:background="var({elementInfo(e.element).token})"></span>
                    {/each}
                  </div>
                  <div class="legend">
                    {#each m.elements as e (e.element)}
                      <span><i style:background="var({elementInfo(e.element).token})"></i>{elementInfo(e.element).name} {Math.round(e.share * 100)}% <span class="dim mono">{whole(e.damage)}</span></span>
                    {/each}
                  </div>
                {:else}
                  <div class="dim">No spell damage with an element on it.</div>
                {/if}
              </td>
            </tr>
          {/if}
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  .name {
    color: var(--text-strong);
  }
  .few td {
    color: var(--text-dim);
  }
  .open {
    background: none;
    border: none;
    color: var(--text-dim);
    cursor: pointer;
    padding: 0 4px 0 0;
    font: inherit;
  }
  .ratio {
    font-family: var(--font-mono);
    font-size: var(--size-small);
  }
  .detail td {
    padding: 4px 6px 8px 22px;
  }
  .numbers {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-bottom: 6px;
  }
  .bar {
    display: flex;
    height: 8px;
    border-radius: var(--radius-small);
    overflow: hidden;
    background: var(--surface-inset);
    margin-bottom: 4px;
  }
  .bar span {
    height: 100%;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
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
