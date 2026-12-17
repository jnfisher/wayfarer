<script lang="ts">
  // A panel over the new page's view (C-175, docs/web-ui.md "The panels"): Parties, Blessings,
  // Stats, Accounts, Dev and Help open in it from the menu or their key, one at a time. It covers
  // the view, which stays mounted underneath (the terminals keep running). Its top has the
  // panel's name and key, and for a panel about one character the characters as chips, the
  // focused one lit (a click focuses another); then a close button. The panel inside is the
  // same component today's drawer shows; this frame gives it the new page's frame, and the
  // theme's tokens do the rest. `Esc` and the panel's key are App.svelte's.
  import type { Snippet } from "svelte";
  import { inertWhile, takeFocus } from "../lib/focus";
  import type { SessionInfo } from "../proto";

  let {
    title,
    keys = "",
    sessions,
    focusedId,
    onfocus,
    onclose,
    covered = false,
    children,
  }: {
    title: string;
    /** The key that opens and closes it, shown beside the title. */
    keys?: string;
    /** For a panel about one character: the characters to pick from at its top. */
    sessions?: SessionInfo[];
    focusedId?: string;
    onfocus?: (id: string) => void;
    onclose: () => void;
    /** Something is open over it (the combat zoom): `inert` until it closes. */
    covered?: boolean;
    children: Snippet;
  } = $props();

</script>

<div class="over" role="dialog" aria-label={title} tabindex="-1" use:inertWhile={covered} use:takeFocus data-panel={title}>
  <header class="top">
    <span class="name">{title}</span>
    {#if keys}<kbd>{keys}</kbd>{/if}
    {#if sessions && onfocus}
      <div class="chips" role="tablist" aria-label="Character">
        {#each sessions as s (s.id)}
          <button
            class="chip"
            class:on={s.id === focusedId}
            role="tab"
            aria-selected={s.id === focusedId}
            title="Show {s.name} here (focuses it)"
            onclick={() => onfocus(s.id)}><span class="dot" data-state={s.state}></span>{s.name}</button
          >
        {/each}
      </div>
    {/if}
    <span class="spacer"></span>
    <button class="close" title="Close ({keys ? `${keys} or ` : ''}Esc)" onclick={onclose}>Esc ✕</button>
  </header>
  <div class="body">{@render children()}</div>
</div>

<style>
  .over {
    position: absolute;
    inset: 0;
    z-index: 25;
    display: flex;
    flex-direction: column;
    min-height: 0;
    color: var(--text);
    background: var(--surface-page);
    font-family: var(--font-ui);
    font-size: var(--size-text);
    line-height: var(--leading);
    outline: none;
  }
  .top {
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 16px;
    border-bottom: var(--border-panel) var(--line);
    min-width: 0;
  }
  .name {
    font-family: var(--font-display);
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--emphasis);
  }
  kbd {
    font: inherit;
    font-size: var(--size-small);
    color: var(--text-dim);
  }
  .chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    min-width: 0;
  }
  button {
    font: inherit;
    color: var(--text);
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    padding: 0 10px;
    cursor: pointer;
  }
  button:hover {
    background: var(--surface-hover);
  }
  .chip {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .chip.on {
    border-color: var(--accent);
    color: var(--text-strong);
    font-weight: 600;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: var(--radius-small);
    background: var(--state-off);
  }
  .dot[data-state="realm"] {
    background: var(--state-good);
  }
  .dot[data-state="menu"],
  .dot[data-state="connecting"],
  .dot[data-state="logon"] {
    background: var(--state-warning);
  }
  .spacer {
    flex: 1;
  }
  /* The panel itself: a column as wide as reads well, scrolling on its own as in the drawer. */
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    width: 100%;
    max-width: 1200px;
    margin: 0 auto;
    padding: 8px 16px;
    box-sizing: border-box;
    background: var(--surface-panel);
  }
</style>
