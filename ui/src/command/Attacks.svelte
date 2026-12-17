<script lang="ts">
  // The focused character's attacks in the Command view (C-170): its sources by share of its
  // damage, each with its average per cast or swing (C-159's rows; an area spell's estimate
  // across the room apart and marked as one), its damage per round, and the bar to the next
  // level with the time to it at this pace.
  import { attackLines, damagePerRound, duration, ELEMENTS, minutesToLevel } from "../lib/command";
  import { startedAt } from "../lib/stats";
  import type { CharacterState, CombatStats } from "../proto";

  let {
    name,
    character,
    combat,
  }: {
    name: string;
    character: CharacterState | null | undefined;
    /** Its combat numbers since they were last reset; undefined until the brain answers. */
    combat: CombatStats | undefined;
  } = $props();

  const lines = $derived(attackLines(combat));
  const perRound = $derived(damagePerRound(combat));
  const c = $derived(character);
  const toLevel = $derived(minutesToLevel(c));
  const percent = $derived(Math.max(0, Math.min(100, c?.exp_percent ?? 0)));
  const whole = (n: number) => Math.round(n).toLocaleString("en-US");
</script>

<section class="attacks" aria-label="{name}'s attacks">
  <header>
    <span class="title">{name} · attacks</span>
    {#if combat}<span class="since" title="The combat numbers count from their last reset">since {startedAt(combat.since)}</span>{/if}
    <span class="spacer"></span>
    {#if perRound !== undefined}
      <span class="rd" title="Its damage per round, blows and spells, on average"><b>{whole(perRound)}</b> dmg/rd</span>
    {/if}
  </header>
  {#each lines as a (a.key)}
    <div class="row">
      <div class="top">
        <span class="label">{a.label}</span>
        <span class="note">{a.note}</span>
        <span class="spacer"></span>
        <span class="per" title="Its damage divided by its {a.unit}s">{whole(a.per)}/{a.unit}</span>
        <span class="share">{Math.round(a.share * 100)}%</span>
      </div>
      <div class="bar" title="{whole(a.damage)} damage seen">
        {#if a.elements.length > 0}
          {#each a.elements as e (e.element)}
            <span
              class="seg"
              style:width="{e.share * 100}%"
              style:background={ELEMENTS[e.element] ? `var(${ELEMENTS[e.element].token})` : null}
              title="{ELEMENTS[e.element]?.name ?? 'element ' + e.element}: {Math.round(e.share * 100)}%"
            ></span>
          {/each}
        {:else}
          <span class="seg plain" style:width="100%"></span>
        {/if}
      </div>
      {#if a.estimate !== undefined}
        <p class="estimate" title="An area spell's line shows the first monster's amount only">
          the line shows one monster's; about {whole(a.estimate)} a cast across the room (an estimate)
        </p>
      {/if}
    </div>
  {:else}
    <p class="empty">{combat ? "No damage counted yet." : "Asking the brain…"}</p>
  {/each}

  <div class="level">
    <div class="top">
      <span>{name} to level {c?.level !== undefined ? c.level + 1 : "?"}</span>
      <span class="spacer"></span>
      <span class="dim">{toLevel !== undefined ? `~${duration(toLevel)} at this pace` : `${percent}%`}</span>
    </div>
    <div class="bar exp"><span class="seg" style:width="{percent}%"></span></div>
  </div>
</section>

<style>
  .attacks {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 10px 12px;
    font-family: var(--font-ui);
    font-size: var(--size-small);
    color: var(--text);
    overflow-y: auto;
  }
  header,
  .top {
    display: flex;
    align-items: baseline;
    gap: 8px;
    white-space: nowrap;
  }
  .title {
    color: var(--text-strong);
    font-weight: 600;
  }
  .since,
  .note,
  .dim {
    color: var(--text-dim);
  }
  .spacer {
    flex: 1;
  }
  .rd b,
  .per {
    font-family: var(--font-mono);
    color: var(--text-strong);
  }
  .share {
    min-width: 4ch;
    text-align: right;
    font-family: var(--font-mono);
    color: var(--text-dim);
  }
  .label {
    color: var(--emphasis);
    font-weight: 600;
  }
  .bar {
    display: flex;
    height: 5px;
    margin-top: 4px;
    background: var(--surface-inset);
    border-radius: var(--radius-small);
    overflow: hidden;
  }
  .seg {
    display: block;
    height: 100%;
    transition: width 300ms ease;
  }
  .seg.plain {
    background: var(--emphasis);
  }
  .bar.exp .seg {
    background: var(--state-exp);
  }
  .estimate,
  .empty {
    margin: 2px 0 0;
    color: var(--text-dim);
  }
  .level {
    margin-top: auto;
    padding: 8px 10px;
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
  }
</style>
