<script lang="ts">
  // Reader (C-169, docs/web-ui.md "Reader"): the pane's game as a page, drawn from the parser's
  // events (lib/reader.ts makes the rows). It lies over the terminal, which carries on beneath
  // and is what the game really sent.
  import { untrack } from "svelte";
  import { RowCache, type Row, type Span } from "../lib/reader";
  import type { ReaderEvent } from "../lib/reader";
  import type { CharacterState } from "../proto";

  let {
    events,
    version,
    character,
  }: {
    /** The character's events the page holds (the dev panel's buffer); not reactive. */
    events: readonly ReaderEvent[];
    /** Changes when this character's `events` did (`eventsVersion`), and only then. */
    version: number;
    character: CharacterState | null;
  } = $props();

  // Rows are kept between builds: a build reads only the new events, and a row it did not
  // change is the same object, so the keyed list below touches only what changed.
  // Only who is here and the room's title come from the character: its other changes (a
  // prompt's hit points) leave the rows alone.
  const cache = new RowCache();
  const here = $derived(character?.here);
  const title = $derived(character?.room_title);
  const rows = $derived.by(() => {
    void version;
    return cache.build(events, { here, title });
  });

  /** Room descriptions opened with "more", and those longer than their two lines, by row. */
  let opened = $state<Record<number, boolean>>({});
  let long = $state<Record<number, boolean>>({});

  // A row the page dropped takes its marks with it.
  $effect(() => {
    const keys = new Set(rows.filter((r) => r.kind === "room").map((r) => r.key));
    untrack(() => {
      for (const marks of [opened, long]) {
        for (const k of Object.keys(marks)) if (!keys.has(Number(k))) delete marks[Number(k)];
      }
    });
  });

  /** Whether a folded description runs past its two lines, measured while it is folded (by
   * its length where nothing is laid out). */
  function folds(el: HTMLElement, key: number) {
    const measure = () => {
      if (el.classList.contains("open")) return;
      const over = el.clientHeight > 0 ? el.scrollHeight > el.clientHeight + 1 : (el.textContent ?? "").length > 120;
      if (long[key] !== over) long[key] = over;
    };
    measure();
    const ro = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    ro?.observe(el);
    return { destroy: () => ro?.disconnect() };
  }

  // Follow the newest row until scrolled up.
  let list = $state<HTMLDivElement>();
  let stick = $state(true);
  $effect(() => {
    void rows;
    if (stick && list) list.scrollTop = list.scrollHeight;
  });
  function onscroll() {
    if (list) stick = list.scrollTop + list.clientHeight >= list.scrollHeight - 4;
  }

  const TOOK_TITLE = { you: "taken by you", foe: "dealt to a monster", player: "taken by a player" };
</script>

{#snippet spans(list: Span[])}
  {#each list as s, i (i)}<span style:color={s.colour ? `var(--game-${s.colour})` : null}>{s.text}</span>{/each}
{/snippet}

{#snippet row(r: Row)}
  {#if r.kind === "command"}
    <div class="command"><span class="caret" aria-hidden="true">›</span> {r.text}</div>
  {:else if r.kind === "room"}
    <section class="room" aria-label="Room: {r.title}">
      <h3>{r.title}</h3>
      {#if r.desc}
        <p class="desc" class:open={opened[r.key]} use:folds={r.key}>{r.desc}</p>
        {#if long[r.key] || opened[r.key]}
          <button class="more" onclick={() => (opened[r.key] = !opened[r.key])}>
            {opened[r.key] ? "less" : "more"}
          </button>
        {/if}
      {/if}
      {#each r.notes as note, i (i)}
        <p class="room-note">{note}</p>
      {/each}
      {#if r.here.length || r.exits.length}
        <div class="chips">
          {#if r.here.length}
            <span class="label">Here</span>
            {#each r.here as c, i (i)}
              <span
                class="chip"
                class:hostile={c.hostile}
                class:boss={c.boss}
                class:player={c.player}
                title={c.boss ? "a boss" : c.hostile ? "hostile" : c.player ? "a player" : null}
                >{c.boss ? "☠ " : ""}{c.name}{c.count ? ` ×${c.count}` : ""}</span
              >
            {/each}
          {/if}
          {#if r.exits.length}
            <span class="label">Exits</span>
            {#each r.exits as x, i (i)}
              <span class="chip exit">{x}</span>
            {/each}
          {/if}
        </div>
      {/if}
    </section>
  {:else if r.kind === "divider"}
    <div class="divider">{r.text}</div>
  {:else if r.kind === "blow"}
    <div class="blow" class:miss={r.miss}>
      <span class="dot took-{r.miss ? 'none' : r.took}" aria-hidden="true"></span>
      <span class="what">{@render spans(r.spans)}</span>
      {#if r.amount !== null}
        <span class="amount took-{r.took}" title={TOOK_TITLE[r.took] + (r.spell ? ", a spell" : "")}
          >{#if r.spell}<span class="spell-mark" aria-label="spell">✦</span>{/if}{r.amount}</span
        >
      {/if}
    </div>
  {:else if r.kind === "talk"}
    <div class="talk">
      <span class="who" style:color={r.colour ? `var(--game-${r.colour})` : null}>{r.who}</span>
      <span class="how">{r.how}</span>
      <span class="msg">{r.msg}</span>
    </div>
  {:else if r.kind === "note"}
    <div class="note tone-{r.tone}">
      <span class="dot" aria-hidden="true"></span>
      <span>{@render spans(r.spans)}</span>
    </div>
  {:else if r.kind === "screen"}
    <div class="screen-row">{r.text}</div>
  {:else}
    <div class="text">{@render spans(r.spans)}</div>
  {/if}
{/snippet}

<div class="reader" bind:this={list} {onscroll} data-testid="reader">
  {#if rows.length}
    <p class="earlier">Earlier lines are in Terminal</p>
    {#each rows as r (r.key)}
      {@render row(r)}
    {/each}
  {:else}
    <p class="earlier">Nothing yet: the game's lines show here as they come. Earlier ones are in Terminal.</p>
  {/if}
</div>

<style>
  .reader {
    position: absolute;
    inset: 0;
    z-index: 5;
    overflow-y: auto;
    padding: 10px 14px 14px;
    font-family: var(--font-ui);
    font-size: var(--size-text);
    line-height: 1.45;
    color: var(--text);
    background: var(--surface-panel);
    overflow-wrap: anywhere;
  }
  .earlier {
    margin: 0 0 8px;
    font-size: var(--size-small);
    color: var(--text-dim);
    text-align: center;
  }
  .command {
    margin: 6px 0 2px;
    font-family: var(--font-mono);
    font-size: var(--size-small);
    color: var(--text-dim);
  }
  .room {
    margin: 6px 0;
    padding: 10px 12px;
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    background: var(--surface-inset);
  }
  .room h3 {
    margin: 0 0 4px;
    font-family: var(--font-display);
    font-size: calc(var(--size-text) + 2px);
    font-variant: small-caps;
    color: var(--accent);
  }
  .desc {
    margin: 0;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }
  .desc.open {
    display: block;
  }
  .more {
    padding: 0;
    border: none;
    background: none;
    font: inherit;
    font-size: var(--size-small);
    color: var(--accent);
    cursor: pointer;
  }
  .room-note {
    margin: 2px 0 0;
    color: var(--text-dim);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 6px;
    margin-top: 8px;
  }
  .label {
    font-size: var(--size-small);
    color: var(--text-dim);
  }
  .label + .chip {
    margin-left: 2px;
  }
  .chip ~ .label {
    margin-left: 10px;
  }
  .chip {
    padding: 0 8px;
    border: var(--border-panel) var(--line-strong);
    border-radius: var(--radius);
    font-size: var(--size-small);
    color: var(--text);
  }
  .chip.hostile {
    border-color: var(--state-danger);
    color: var(--state-danger);
  }
  .chip.boss {
    font-weight: 700;
  }
  .chip.player {
    border-style: dashed;
  }
  .chip.exit {
    border-color: var(--state-good);
    color: var(--state-good);
  }
  .divider {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 6px 0 2px;
    font-size: var(--size-small);
    font-weight: 600;
    color: var(--emphasis);
  }
  .divider::after {
    content: "";
    flex: 1;
    border-top: 1px solid var(--line);
  }
  .blow,
  .note {
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 1px 0;
  }
  .what {
    flex: 1;
    min-width: 0;
  }
  .blow.miss {
    opacity: 0.55;
  }
  .dot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: var(--radius-small);
    background: var(--text-dim);
    transform: translateY(-1px);
  }
  .amount {
    flex: none;
    min-width: 3ch;
    text-align: right;
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    font-weight: 600;
  }
  .spell-mark {
    margin-right: 4px;
    font-size: 0.8em;
    opacity: 0.8;
  }
  .took-you {
    color: var(--state-danger);
  }
  .dot.took-you {
    background: var(--state-danger);
  }
  .took-foe {
    color: var(--state-good);
  }
  .dot.took-foe {
    background: var(--state-good);
  }
  .took-player {
    color: var(--state-warning);
  }
  .dot.took-player {
    background: var(--state-warning);
  }
  .talk {
    padding: 1px 0;
  }
  .who {
    font-weight: 700;
    color: var(--text-strong);
  }
  .how {
    margin: 0 4px;
    font-size: var(--size-small);
    color: var(--text-dim);
  }
  .tone-death .dot {
    background: var(--state-danger);
  }
  .tone-exp .dot {
    background: var(--state-exp);
  }
  .tone-loot .dot {
    background: var(--state-loot);
  }
  .screen-row {
    margin: 4px 0;
    font-size: var(--size-small);
    font-style: italic;
    color: var(--text-dim);
  }
  .text {
    white-space: pre-wrap;
  }
</style>
