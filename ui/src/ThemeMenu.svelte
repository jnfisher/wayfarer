<script lang="ts">
  // The theme switcher on the bar (C-165, docs/web-ui.md "Themes"): the four by name, the
  // current one ticked. A pick applies at once and is kept for this browser.
  import { currentTheme, onThemeChange, setTheme, THEMES, type ThemeName } from "./lib/theme";

  let open = $state(false);
  let current = $state<ThemeName>(currentTheme());
  // Switching pages with no choice made shows that page's default theme.
  $effect(() => onThemeChange((name) => (current = name)));
  let root: HTMLElement;

  function pick(name: ThemeName) {
    setTheme(name);
    open = false;
  }

  function onpointerdown(e: PointerEvent) {
    if (open && !root.contains(e.target as Node)) open = false;
  }

  function onkeydown(e: KeyboardEvent) {
    if (open && e.key === "Escape") {
      open = false;
      e.stopPropagation();
    }
  }
</script>

<svelte:window {onpointerdown} />

<span class="theme" bind:this={root}>
  <button
    class="open"
    class:on={open}
    aria-haspopup="menu"
    aria-expanded={open}
    title="Theme: colours and type only; every theme has the same screens"
    onclick={() => (open = !open)}>theme</button
  >
  {#if open}
    <ul class="menu" role="menu" tabindex="-1" {onkeydown}>
      {#each THEMES as t (t.name)}
        <li role="none">
          <button
            role="menuitemradio"
            aria-checked={current === t.name}
            class:current={current === t.name}
            title={t.note}
            onclick={() => pick(t.name)}
          >
            <span class="tick">{current === t.name ? "✓" : " "}</span>
            {t.label}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</span>

<style>
  .theme {
    position: relative;
  }
  .open {
    font: inherit;
    line-height: 16px;
    padding: 0 1ch;
    color: var(--text);
    background: var(--surface-overlay);
    border: none;
    border-radius: var(--radius-small);
    cursor: pointer;
  }
  .open.on {
    color: var(--text-on-fill);
    background: var(--accent);
  }
  .menu {
    position: absolute;
    right: 0;
    top: 100%;
    z-index: 40;
    min-width: 22ch;
    margin: 2px 0 0;
    padding: 2px;
    list-style: none;
    background: var(--surface-overlay);
    border: var(--border-panel) var(--line-strong);
    border-radius: var(--radius);
  }
  .menu button {
    display: block;
    width: 100%;
    font: inherit;
    line-height: 16px;
    padding: 2px 1ch;
    text-align: left;
    white-space: pre;
    color: var(--text);
    background: none;
    border: none;
    border-radius: var(--radius-small);
    cursor: pointer;
  }
  .menu button:hover {
    color: var(--text-on-fill);
    background: var(--accent);
  }
  .menu button.current {
    color: var(--text-strong);
  }
  .tick {
    color: var(--state-good);
  }
  .menu button:hover .tick {
    color: inherit;
  }
</style>
