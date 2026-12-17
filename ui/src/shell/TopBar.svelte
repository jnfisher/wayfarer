<script lang="ts">
  // The new page's top bar (C-166, docs/web-ui.md "The new page"): the name, the views (Command
  // and Play, C-170), the party's exp per hour with a line of the last hour, Pause all and the
  // menu. The menu opens every panel today's bar opens, the theme switcher and the way back.
  import { MENU, rate, sparkline, VIEWS, type ExpHistory, type MenuItem, type View } from "../lib/shell";
  import { currentTheme, onThemeChange, setTheme, THEMES, type ThemeName } from "../lib/theme";
  import type { ConnectionStatus } from "../lib/gateway";

  let {
    expRate,
    history,
    now,
    pauseLabel,
    pauseDisabled,
    status,
    active,
    view,
    onview,
    onpauseall,
    onmenu,
    open = $bindable(false),
  }: {
    /** The party's exp per hour. */
    expRate: number;
    history: ExpHistory;
    /** When the history was last sampled, for its time axis. */
    now: number;
    pauseLabel: string;
    pauseDisabled: boolean;
    status: ConnectionStatus;
    /** The panel open now, ticked in the menu. */
    active: MenuItem | null;
    /** The view showing. */
    view: View;
    onview: (view: View) => void;
    onpauseall: () => void;
    onmenu: (item: MenuItem) => void;
    /** The menu is open: Esc closes it before anything under it (App.svelte). */
    open?: boolean;
  } = $props();

  const SPARK_W = 60;
  const SPARK_H = 16;
  const points = $derived(sparkline(history, now, SPARK_W, SPARK_H));

  let theme = $state<ThemeName>(currentTheme());
  $effect(() => onThemeChange((name) => (theme = name)));
  let root: HTMLElement;

  function pick(item: MenuItem) {
    open = false;
    onmenu(item);
  }

  function onpointerdown(e: PointerEvent) {
    if (open && !root.contains(e.target as Node)) open = false;
  }

  // On the window: focus stays on the Menu button (or wherever it was) while the menu is open.
  function onkeydown(e: KeyboardEvent) {
    if (open && e.key === "Escape") open = false;
  }
</script>

<svelte:window {onpointerdown} {onkeydown} />

<header class="top">
  <span class="name">wayfarer</span>
  <nav class="views" aria-label="Views">
    {#each VIEWS as v (v.view)}
      <button
        class="view"
        class:on={view === v.view}
        aria-current={view === v.view ? "page" : undefined}
        title={v.title}
        onclick={() => onview(v.view)}>{v.label}</button
      >
    {/each}
  </nav>
  <span class="spacer"></span>
  <span class="conn {status}" title="The connection to the gateway">{status === "open" ? "connected" : status}</span>
  <span class="exp" title="The party's exp per hour: the sum over the characters in the realm, and the last hour">
    <svg width={SPARK_W} height={SPARK_H} aria-hidden="true">
      {#if points}<polyline {points} />{/if}
    </svg>
    <b>{rate(expRate)}</b> exp/h
  </span>
  <button
    class="pause"
    class:holding={pauseLabel !== "Pause all"}
    disabled={pauseDisabled}
    title="Pause every running bot; again puts back the ones it paused (Shift+F9)"
    onclick={onpauseall}>{pauseLabel} <kbd>⇧F9</kbd></button
  >
  <span class="menu" bind:this={root}>
    <button class="open" class:on={open} aria-haspopup="menu" aria-expanded={open} onclick={() => (open = !open)}
      >Menu</button
    >
    {#if open}
      <ul role="menu" tabindex="-1" aria-label="Menu">
        {#each MENU as m (m.item)}
          <li role="none">
            <button role="menuitem" class:current={active === m.item} onclick={() => pick(m.item)}>
              <span>{m.label}</span><kbd>{m.keys}</kbd>
            </button>
          </li>
          {#if m.item === "help"}
            <li role="separator" class="sep">Theme</li>
            {#each THEMES as t (t.name)}
              <li role="none">
                <button
                  role="menuitemradio"
                  aria-checked={theme === t.name}
                  class:current={theme === t.name}
                  title={t.note}
                  onclick={() => setTheme(t.name)}
                >
                  <span>{theme === t.name ? "✓ " : ""}{t.label}</span><kbd></kbd>
                </button>
              </li>
            {/each}
            <li role="separator" class="sep"></li>
          {/if}
        {/each}
      </ul>
    {/if}
  </span>
</header>

<style>
  .top {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 36px;
    padding: 0 12px;
    color: var(--text);
    background: var(--surface-page);
    border-bottom: var(--border-panel) var(--line);
    font-family: var(--font-ui);
    font-size: var(--size-text);
  }
  .name {
    font-family: var(--font-display);
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-strong);
  }
  .views {
    display: flex;
    gap: 4px;
  }
  button {
    font: inherit;
    color: var(--text);
    background: transparent;
    border: var(--border-panel) transparent;
    border-radius: var(--radius-small);
    padding: 2px 8px;
    cursor: pointer;
  }
  button:hover:not(:disabled) {
    background: var(--surface-hover);
  }
  .view.on {
    color: var(--text-strong);
    background: var(--surface-raised);
  }
  .spacer {
    flex: 1;
  }
  .conn {
    font-size: var(--size-small);
    color: var(--text-dim);
  }
  .conn.open {
    color: var(--conn-open);
  }
  .conn.down,
  .conn.refused {
    color: var(--conn-down);
  }
  .exp {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-dim);
  }
  .exp b {
    font-family: var(--font-mono);
    color: var(--state-exp);
  }
  polyline {
    fill: none;
    stroke: var(--state-exp);
    stroke-width: 1.5;
  }
  .pause {
    color: var(--state-paused);
    border-color: var(--state-paused);
  }
  .pause.holding {
    color: var(--text-on-fill);
    background: var(--state-paused);
  }
  .pause:disabled {
    color: var(--text-dim);
    border-color: var(--line);
    cursor: default;
  }
  kbd {
    font: inherit;
    font-size: var(--size-small);
    opacity: 0.8;
  }
  .menu {
    position: relative;
  }
  .open {
    border-color: var(--line);
  }
  .open.on,
  .open.on:hover {
    color: var(--text-on-fill);
    background: var(--accent);
  }
  ul {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    z-index: 30;
    min-width: 220px;
    margin: 0;
    padding: 4px;
    list-style: none;
    background: var(--surface-overlay);
    border: var(--border-panel) var(--line-strong);
    border-radius: var(--radius);
  }
  ul button {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    width: 100%;
    text-align: left;
  }
  ul button.current {
    color: var(--accent);
  }
  .sep {
    margin: 4px 0;
    padding: 2px 8px 0;
    border-top: var(--border-panel) var(--line);
    font-size: var(--size-small);
    color: var(--text-dim);
  }
</style>
