<script lang="ts">
  // The party's log in the Command view (C-170): the last lines that matter from every member
  // of the focused character's party, by time, newest at the bottom; amounts as chips, each with
  // its element's mark where the combat numbers know the spell's. It keeps to the bottom while
  // it is there, and stays where it was scrolled to otherwise.
  import { ELEMENTS, logClock, type LogEntry } from "../lib/command";

  let { entries, empty }: { entries: LogEntry[]; empty: string } = $props();

  let box: HTMLDivElement | undefined = $state();
  let atBottom = true;

  function onscroll() {
    if (!box) return;
    atBottom = box.scrollHeight - box.scrollTop - box.clientHeight < 24;
  }

  $effect.pre(() => {
    void entries;
    if (box) atBottom = box.scrollHeight - box.scrollTop - box.clientHeight < 24;
  });
  $effect(() => {
    void entries;
    if (box && atBottom) box.scrollTop = box.scrollHeight;
  });
</script>

<div class="log" bind:this={box} {onscroll} role="log" aria-label="The party's log">
  {#each entries as e (e.id)}
    <div class="entry {e.kind}">
      <span class="at">{logClock(e.at)}</span>
      <span class="who">{e.who ?? ""}</span>
      <span class="text">{e.text}</span>
      {#each e.chips as chip, i (i)}
        {@const el = chip.element !== undefined ? ELEMENTS[chip.element] : undefined}
        <span
          class="chip"
          style:--el={el ? `var(${el.token})` : null}
          class:el={el !== undefined}
          title={el ? `${chip.amount} ${el.name}` : String(chip.amount)}
          >{#if el}<span class="mark">{el.mark}</span>{/if}{e.kind === "heal" ? "+" : ""}{chip.amount}</span
        >
      {/each}
    </div>
  {:else}
    <p class="empty">{empty}</p>
  {/each}
</div>

<style>
  .log {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 12px;
    font-family: var(--font-mono);
    font-size: var(--size-small);
    color: var(--text);
    background: var(--surface-page);
  }
  .entry {
    display: flex;
    align-items: baseline;
    gap: 8px;
    line-height: 1.6;
    white-space: nowrap;
  }
  .at {
    flex: none;
    color: var(--text-dim);
  }
  .who {
    flex: none;
    min-width: 8ch;
    color: var(--state-party);
    font-family: var(--font-ui);
  }
  .text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .kill .text,
  .exp .text {
    color: var(--state-exp);
  }
  .taken .text {
    color: var(--state-fighting);
  }
  .heal .text {
    color: var(--state-health);
  }
  .loot .text {
    color: var(--state-loot);
  }
  .death .text {
    color: var(--state-danger);
    font-weight: 600;
  }
  .flee .text {
    color: var(--state-fleeing);
  }
  .notice .text {
    color: var(--accent);
    font-family: var(--font-ui);
  }
  .warning .text {
    color: var(--state-warning);
    font-family: var(--font-ui);
  }
  .chip {
    flex: none;
    padding: 0 5px;
    color: var(--text-strong);
    background: var(--surface-inset);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
  }
  .chip.el {
    border-color: var(--el);
  }
  .mark {
    margin-right: 3px;
    color: var(--el);
  }
  .taken .chip {
    color: var(--state-fighting);
  }
  .heal .chip {
    color: var(--state-health);
  }
  .empty {
    margin: 0;
    color: var(--text-dim);
    font-family: var(--font-ui);
  }
</style>
