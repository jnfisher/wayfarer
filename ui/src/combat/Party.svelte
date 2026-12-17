<script lang="ts">
  // The party side by side (C-173), as the combat zoom has it (C-125): damage a round, the
  // swing's and the backstab's hit rates, the backstab's average, how often monsters hit each,
  // and kills, over the same window. A name shows that member.
  import type { PartyLine } from "../lib/combat-zoom";
  import { MIN_SAMPLE } from "../lib/stats";

  let { lines, current, onpick }: { lines: PartyLine[]; current: string | undefined; onpick: (id: string) => void } =
    $props();
</script>

<section class="panel party" aria-label="The party">
  <header>
    <span class="title">The party</span>
    <span class="dim">side by side; a name shows it</span>
  </header>
  <table>
    <thead>
      <tr>
        <th class="l"></th>
        <th title="Damage a round">Dmg / rd</th>
        <th title="The swing's hit rate">Swing</th>
        <th title="The backstab's hit rate">Bs hit</th>
        <th title="The backstab's average">Bs avg</th>
        <th title="How often monsters hit it">Hit by</th>
        <th>Kills</th>
      </tr>
    </thead>
    <tbody>
      {#each lines as l (l.session)}
        <tr class:few={l.few} class:on={l.session === current} data-party={l.name} title={l.few ? `Fewer than ${MIN_SAMPLE} rounds` : undefined}>
          <td class="l"><button class="link" onclick={() => onpick(l.session)}>{l.name}</button></td>
          <td>{l.round}</td>
          <td>{l.swingHit}</td>
          <td>{l.bsHit}</td>
          <td>{l.bsAvg}</td>
          <td>{l.takenHit}</td>
          <td>{l.kills}</td>
        </tr>
      {/each}
    </tbody>
  </table>
</section>

<style>
  .few td {
    color: var(--text-dim);
  }
  .on .link {
    color: var(--emphasis);
    font-weight: 600;
  }
</style>
