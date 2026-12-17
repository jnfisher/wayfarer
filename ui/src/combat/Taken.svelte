<script lang="ts">
  // What the character took (C-173): by kind (blows, spells by element), the blows dodged and
  // deflected, by attacker, the lowest HP and mana, and the blows taken for a ward.
  import { attackers, takenKinds } from "../lib/combat";
  import { whole } from "../lib/damage";
  import { takenLine } from "../lib/stats";
  import type { CombatStats } from "../proto";

  let { c }: { c: CombatStats } = $props();

  const kinds = $derived(takenKinds(c.taken));
  const by = $derived(attackers(c.monsters));
</script>

<section class="panel taken" aria-label="Taken">
  <header>
    <span class="title">Taken</span>
    <span class="spacer"></span>
    <span class="mono dim">
      {[
        c.lowest_hp !== undefined && `lowest HP ${c.lowest_hp}`,
        c.lowest_mana !== undefined && `lowest mana ${c.lowest_mana}`,
      ]
        .filter(Boolean)
        .join(" · ")}
    </span>
  </header>
  {#if c.taken}
    <div class="line" data-taken title="Monster blows at the character: deflected means the armour took it all">
      {takenLine(c.taken)}
    </div>
  {/if}
  {#if c.intercepts > 0}
    <div class="line dim" data-intercepts>took {whole(c.intercepts)} blows for the ward it guards</div>
  {/if}
  {#if kinds.length === 0 && by.length === 0}
    <p class="empty">Nothing taken in this window.</p>
  {:else}
    <div class="kinds">
      {#each kinds as k (k.key)}
        <div class="kind" data-kind={k.key}>
          <i style:background="var({k.token})"></i>
          <span>{k.label}</span>
          <span class="track"><span class="fill" style:width="{k.share * 100}%" style:background="var({k.token})"></span></span>
          <span class="mono">{whole(k.damage)}</span>
          <span class="mono dim">{k.count > 0 ? `${whole(k.count)}×` : ""}</span>
        </div>
      {/each}
    </div>
    {#if by.length > 0}
      <table>
        <thead>
          <tr>
            <th class="l">By attacker</th>
            <th>Damage</th>
            <th>Share</th>
            <th>Blows</th>
            <th title="Its blows that hit the character">Hit</th>
            <th title="Its damage a round of the character's fighting it">Per round</th>
          </tr>
        </thead>
        <tbody>
          {#each by as a (a.name)}
            <tr data-attacker={a.name}>
              <td class="l">{a.name}</td>
              <td>{whole(a.taken)}</td>
              <td>{Math.round(a.share * 100)}%</td>
              <td>{whole(a.blows)}</td>
              <td>{a.hitRate}</td>
              <td>{a.perRound}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  {/if}
</section>

<style>
  .line {
    margin-bottom: 6px;
    color: var(--state-warning);
  }
  .line.dim {
    color: var(--text-dim);
  }
  .kinds {
    display: flex;
    flex-direction: column;
    gap: 3px;
    margin-bottom: 8px;
  }
  .kind {
    display: grid;
    grid-template-columns: 10px 110px 1fr 70px 50px;
    align-items: center;
    gap: 6px;
  }
  .kind i {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-small);
  }
  .kind .mono {
    text-align: right;
  }
  .track {
    height: 6px;
    background: var(--surface-inset);
    border-radius: var(--radius-small);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
  }
</style>
