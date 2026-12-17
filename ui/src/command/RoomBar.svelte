<script lang="ts">
  // The focused character's room in the Command view (C-170): its title, what kind of room it is
  // in a few words, who and what is here as chips (C-164), the exits and Map. It looks the same
  // in every room: no mood.
  import { roomWords } from "../lib/command";
  import type { CharacterState, MapRoomCard } from "../proto";

  let {
    name,
    character,
    card,
    onmap,
  }: {
    /** Whose room it is. */
    name: string;
    character: CharacterState | null | undefined;
    /** The room's card from the brain, when it is this room's. */
    card: MapRoomCard | undefined;
    onmap: () => void;
  } = $props();

  const c = $derived(character);
  const here = $derived(c?.here);
  const words = $derived(roomWords(card, here));
  const title = $derived(c?.room_title ?? c?.position?.title ?? "");
</script>

<section class="room" aria-label="{name}'s room">
  <div class="top">
    <h2 title={title}>{title || "Somewhere unknown"}</h2>
    {#if words}<span class="words">{words}</span>{/if}
    <span class="spacer"></span>
    <button title="The map panel on {name} (Alt+M)" onclick={onmap}>Map · M</button>
    <span class="dim">exits</span>
    {#each c?.room_exits ?? [] as x, i (i)}
      <span class="exit">{x}</span>
    {:else}
      <span class="dim">none known</span>
    {/each}
  </div>
  <div class="chips">
    {#each here?.monsters ?? [] as m (m.name)}
      <span
        class="chip monster"
        class:hostile={m.hostile}
        class:boss={m.boss}
        class:fought={m.fought}
        title="{m.hostile ? 'Hostile' : 'Not hostile'}{m.boss ? ', a boss' : ''}{m.fought ? ', being fought' : ''}"
        >{m.boss ? "☠ " : ""}{m.name}{m.count > 1 ? ` ×${m.count}` : ""}</span
      >
    {/each}
    {#each here?.players ?? [] as p (p.name)}
      <span class="chip player" class:ours={p.ours} title={p.ours ? "One of ours" : "A player"}>{p.name}</span>
    {/each}
    {#each here?.items ?? [] as i (i.name)}
      <span class="chip item" title="On the floor">{i.name}{i.count > 1 ? ` ×${i.count}` : ""}</span>
    {/each}
    {#each here?.coins ?? [] as k (k.coin)}
      <span class="chip coins" title="On the floor">{k.count} {k.coin}</span>
    {/each}
    {#if !here}
      <span class="dim">Who is here is not known (dark, or the room is not known)</span>
    {/if}
  </div>
</section>

<style>
  .room {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 12px;
    font-family: var(--font-ui);
    font-size: var(--size-small);
    color: var(--text);
    background: var(--surface-panel);
    border-bottom: var(--border-panel) var(--line);
  }
  .top {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
    white-space: nowrap;
  }
  h2 {
    margin: 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-family: var(--font-display);
    font-size: var(--size-large);
    font-variant: small-caps;
    font-weight: 600;
    color: var(--text-strong);
  }
  .words {
    color: var(--text-dim);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .spacer {
    flex: 1;
  }
  .dim {
    color: var(--text-dim);
  }
  button {
    font: inherit;
    color: var(--emphasis);
    background: transparent;
    border: var(--border-panel) var(--line-strong);
    border-radius: var(--radius-small);
    padding: 0 8px;
    cursor: pointer;
  }
  button:hover {
    background: var(--surface-hover);
  }
  .exit {
    padding: 0 6px;
    font-family: var(--font-mono);
    color: var(--text-strong);
    border: var(--border-panel) var(--line-strong);
    border-radius: var(--radius-small);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .chip {
    padding: 0 8px;
    color: var(--text);
    background: var(--surface-inset);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    white-space: nowrap;
  }
  .chip.hostile {
    color: var(--state-fighting);
    border-color: var(--state-fighting);
  }
  .chip.boss {
    font-weight: 600;
  }
  .chip.fought {
    color: var(--text-on-fill);
    background: var(--state-fighting);
  }
  .chip.player {
    color: var(--info);
  }
  .chip.player.ours {
    color: var(--state-party);
    border-color: var(--state-party);
  }
  .chip.item {
    color: var(--state-loot);
  }
  .chip.coins {
    color: var(--state-loot);
    border-style: dashed;
  }
</style>
