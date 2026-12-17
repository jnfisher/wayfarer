<script lang="ts">
  // The walk bar under a map (docs/web-ui.md "The map", "Walking"), shared by today's map panel
  // and the new one (C-171): a Go to's destination, step and commands, kept greyed while the bot
  // fights or plans the next leg (C-087); else the loop the bot runs and its stop (C-092).
  import type { Snippet } from "svelte";
  import { loopBar, walkBar, walkText } from "../lib/map";
  import type { CharacterState, RoomKey, SessionInfo, Walking } from "../proto";

  interface Props {
    session: SessionInfo;
    character: CharacterState | undefined;
    /** A room's name, for the loop's stop. */
    roomName: (k: RoomKey) => string | undefined;
    onstop: (session: string) => void;
    /** What the bar says with no walk and no loop. */
    idle: Snippet;
  }

  let { session, character, roomName, onstop, idle }: Props = $props();

  const walking = $derived(character?.walking);
  // The last leg of a Go to seen for this session: kept while the bot fights or plans the next
  // leg, so the walk bar stays (C-087).
  let lastWalk = $state<{ session: string; walking: Walking } | undefined>(undefined);
  $effect.pre(() => {
    if (session && walking) lastWalk = { session: session.id, walking };
    else if (!character?.bot?.journey || character.bot.state === "stopped") lastWalk = undefined;
  });
  // The loop the bot runs has the bar while no Go to is on: its legs are walks too (C-092).
  const lbar = $derived(loopBar(character?.bot, walking, roomName));
  const bar = $derived(
    lbar ? undefined : walkBar(walking, character?.bot, lastWalk && lastWalk.session === session?.id ? lastWalk.walking : undefined),
  );
  const route = $derived(walkText(bar?.walking));
  const loopRoute = $derived(walkText(lbar?.walking));
</script>

<div class="bar" aria-label="Walk">
  {#if bar}
    <span class="to">→ {bar.name}</span>
    {#if bar.walking?.short_of}
      <span class="short">one room short of {bar.walking.short_of.name}{bar.walking.short_of.bosses.length
          ? ` (boss: ${bar.walking.short_of.bosses.join(", ")})`
          : ""}</span
      >
    {/if}
    {#if character?.bot?.journey?.passive}
      <span class="short">not fighting on the way</span>
    {/if}
    {#if bar.walking}
      <span class="dim">step {bar.walking.step}, {bar.walking.steps_left} left</span>
    {/if}
    {#if bar.paused}
      <span class="paused" title="The Go to goes on when this is done">{bar.paused}</span>
    {/if}
    <button class="stop" onclick={() => onstop(session.id)}>stop</button>
    <div class="route" class:stale={!!bar.paused}>{route || "…"}</div>
  {:else if lbar}
    <span class="to">↻ {lbar.name}</span>
    <span class="short">{lbar.progress}{lbar.stop ? `: ${lbar.stop}` : ""}</span>
    {#if lbar.walking}
      <span class="dim">step {lbar.walking.step}, {lbar.walking.steps_left} left</span>
    {/if}
    <button class="stop" onclick={() => onstop(session.id)}>stop</button>
    {#if lbar.walking}<div class="route">{loopRoute || "…"}</div>{/if}
  {:else}
    {@render idle()}
  {/if}
</div>

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 1ch;
    padding: 2px 1ch;
    border-bottom: 1px solid var(--line);
  }
  .paused {
    color: var(--emphasis);
  }
  .route.stale {
    color: var(--text-dim);
  }
  .to {
    color: var(--state-good);
  }
  .short {
    color: var(--emphasis);
  }
  .route {
    flex-basis: 100%;
    color: var(--text-strong);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  button {
    font: inherit;
    line-height: 16px;
    padding: 0 1ch;
    border: none;
    cursor: pointer;
    border-radius: var(--radius-small);
  }
  .stop {
    background: var(--state-danger);
    color: var(--text-on-fill);
  }
  .dim {
    color: var(--text-dim);
  }
</style>
