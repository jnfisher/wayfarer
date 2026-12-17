<script lang="ts">
  // A marked exit's card on the new map (C-171): what `map_exit` says of it (C-163): what it
  // is, what it needs, whether this character has it, and what the bot does there.
  import type { MapExitCard } from "../proto";
  import { exitHas, exitTitle } from "../lib/map-cards";

  interface Props {
    card: MapExitCard | undefined;
    /** What the mark says, until the card comes: `locked, south`. */
    fallback: string;
    who: string;
    locked: string | null;
    /** Where it leads, for the third button: `Show Newhaven`, or nothing to show. */
    showLabel: string | null;
    /** The room it is taken from is the character's: Stop short is no walk. */
    fromHere: boolean;
    /** Walk through it (to the room it leads to). */
    ongo: () => void;
    /** Walk to the room it is taken from, and stop. */
    onshort: () => void;
    onshow: () => void;
    onclose: () => void;
  }

  let { card, fallback, who, locked, showLabel, fromHere, ongo, onshort, onshow, onclose }: Props = $props();
  const has = $derived(card ? exitHas(card, who) : undefined);
</script>

<div class="card" role="dialog" aria-label="Exit {card ? exitTitle(card) : fallback}">
  <div class="head">
    <div class="name">{card ? exitTitle(card) : fallback}</div>
    <button class="x" aria-label="Close" onclick={onclose}>×</button>
  </div>
  {#if !card}
    <p class="dim">Asking the brain…</p>
  {:else}
    {#if card.needs}
      <p class="needs">Needs {card.needs}</p>
    {/if}
    {#if has}
      <p class={has.tone}>{has.text}</p>
    {/if}
    <p class="does">{card.does}</p>
    {#if !card.passes}
      <p class="bad">Routes do not take it for {who}.</p>
    {/if}
  {/if}
  <div class="acts">
    <button
      class="go"
      disabled={!!locked || (card ? !card.passes : true)}
      title={locked ?? (card && !card.passes ? `${who} cannot pass it` : "Walk to the room it leads to")}
      onclick={ongo}>Go through</button
    >
    <button disabled={!!locked || fromHere} title={locked ?? "Walk to the room it is taken from, and stop there"} onclick={onshort}
      >Stop short</button
    >
    {#if showLabel}
      <button onclick={onshow}>{showLabel}</button>
    {/if}
  </div>
</div>

<style>
  .card {
    width: 290px;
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
  p {
    margin: 6px 0;
  }
  .needs {
    color: var(--text-dim);
  }
  .good {
    color: var(--state-good);
  }
  .bad {
    color: var(--state-danger);
  }
  .dim {
    color: var(--text-dim);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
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
    color: var(--text-on-fill);
    background: var(--accent);
    border-color: var(--accent);
  }
  .x {
    padding: 0 4px;
    background: none;
    border: none;
    color: var(--text-dim);
  }
</style>
