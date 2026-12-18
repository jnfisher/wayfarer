<script lang="ts">
  // A room's card on the new map (C-171): what `map_room` says of it (C-163) and what to do
  // there. No names on the map itself: this is where a room is named.
  import type { MapRoomCard } from "../proto";
  import { bossLine, capital, distanceLine, exitChips, kindLine, trainerLine } from "../lib/map-cards";

  interface Props {
    /** The card; undefined while the brain is asked. */
    card: MapRoomCard | undefined;
    /** `map:room`: the name until the card comes, then beside the room's kind. */
    fallback: string;
    /** The character's name. */
    who: string;
    /** The character is in this room. */
    here: boolean;
    /** A boss lair (from the sheet): Go here stops short of it unless unticked. */
    lair: boolean;
    /** Why the character's own walks are off, or null. */
    locked: string | null;
    /** The loop picked in the loops list, which Add to loop adds to; null: none picked. */
    base: string | null;
    ongo: (stopShort: boolean | undefined) => void;
    onstage: () => void;
    oncentre: () => void;
    onexit: (dir: string) => void;
    onclose: () => void;
  }

  let { card, fallback, who, here, lair, locked, base, ongo, onstage, oncentre, onexit, onclose }: Props = $props();

  /** "stop short" of a lair: ticked on each card. */
  let short = $state(true);
  $effect(() => {
    void fallback;
    short = true;
  });

  const SHOWN_ITEMS = 8;
  const items = $derived(card?.shop?.items ?? []);
</script>

<div class="card" role="dialog" aria-label="Room {card?.name ?? fallback}">
  <div class="head">
    <div>
      <div class="name">{card?.name ?? fallback}</div>
      {#if card}
        <div class="kind">
          <span class="key" title="map:room">{fallback}</span>{#if kindLine(card)}{" · "}<span>{kindLine(card)}</span>{/if}
        </div>
      {/if}
    </div>
    <button class="x" aria-label="Close" onclick={onclose}>×</button>
  </div>
  {#if !card}
    <p class="dim">Asking the brain…</p>
  {:else}
    <dl>
      {#if card.spawns?.length}
        <dt>Spawns</dt>
        <dd>{card.spawns.join(", ")}</dd>
      {/if}
      {#if card.shop}
        <dt>{capital(card.shop.kind)}</dt>
        <dd>
          {#if trainerLine(card)}
            Trains {trainerLine(card)}
          {:else if card.shop.kind === "bank"}
            Deposit, withdraw, balance
          {:else if items.length > 0}
            <span title={items.join(", ")}
              >{items.slice(0, SHOWN_ITEMS).join(", ")}{items.length > SHOWN_ITEMS ? `, and ${items.length - SHOWN_ITEMS} more` : ""}</span
            >
          {:else}
            {card.shop.name}
          {/if}
        </dd>
      {/if}
      {#if card.bosses?.length}
        <dt>Bosses</dt>
        <dd>
          {#each card.bosses as b (b.name)}
            <div class="boss"><span class="bossname">{b.name}</span> <span class="dim">{bossLine(b, who)}</span></div>
          {/each}
        </dd>
      {/if}
      <dt>Distance</dt>
      <dd class:bad={card.no_route}>{distanceLine(card, who, here)}</dd>
      {#if card.exits.length > 0}
        <dt>Exits</dt>
        <dd class="chips">
          {#each exitChips(card) as e (e.dir)}
            <button class="chip" class:marked={e.marked} class:barred={e.barred} title={e.title} onclick={() => onexit(e.dir)}
              >{e.word}</button
            >
          {/each}
        </dd>
      {/if}
    </dl>
  {/if}
  <div class="acts">
    <button
      class="go"
      disabled={!!locked || here || !!card?.no_route}
      title={locked ?? (card?.no_route ? "No route: see Distance" : "Walk there (a double click on the room does too)")}
      onclick={() => ongo(lair ? short : undefined)}>Go here</button
    >
    {#if lair}
      <label title="Stop in the room before the lair, to look before going in"
        ><input type="checkbox" bind:checked={short} /> stop short</label
      >
    {/if}
    <button disabled={!base} title={base ? `Put this room in a loop made from ${base}` : "Pick a loop in the loop list first"} onclick={onstage}
      >Add to loop</button
    >
    <button onclick={oncentre}>Centre here</button>
  </div>
</div>

<style>
  .card {
    width: 300px;
    max-width: 100%;
    box-sizing: border-box;
    padding: 10px 12px;
    color: var(--text);
    background: var(--surface-overlay);
    border: var(--border-panel) var(--line-strong);
    border-radius: var(--radius);
    font-family: var(--font-ui);
    font-size: var(--size-small);
    box-shadow: 0 6px 24px var(--scrim);
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 1ch;
  }
  .name {
    color: var(--text-strong);
    font-weight: 600;
    font-size: var(--size-text);
  }
  .kind {
    color: var(--info);
  }
  .key {
    color: var(--text-dim);
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 12px;
    margin: 8px 0;
  }
  dt {
    color: var(--text-dim);
  }
  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  dd.bad {
    color: var(--state-danger);
  }
  .bossname {
    color: var(--state-danger);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .chip {
    padding: 0 6px;
    color: var(--accent);
    background: none;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-small);
  }
  .chip.marked {
    color: var(--emphasis);
  }
  .chip.barred {
    color: var(--state-danger);
    text-decoration: line-through;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  label {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--text-dim);
  }
  button {
    font: inherit;
    padding: 2px 8px;
    color: var(--text-on-raised);
    background: var(--surface-raised);
    border: 1px solid var(--line);
    border-radius: var(--radius-small);
    cursor: pointer;
  }
  button:disabled {
    color: var(--text-dim);
    cursor: default;
  }
  .go:not(:disabled) {
    color: var(--state-good);
    border-color: var(--state-good);
  }
  .x {
    padding: 0 4px;
    background: none;
    border: none;
    color: var(--text-dim);
  }
  .dim {
    color: var(--text-dim);
  }
  p {
    margin: 8px 0;
  }
</style>
