<script lang="ts">
  // wayfarer's help: the keys (lib/keys.ts, the one table), the state badges and the files.
  // Today's page shows it over the focused tile with its own box; the new page (C-175) shows it
  // as a panel over the view, in the panel's frame (shell/Panel.svelte), from its own table of
  // the new page's views, panes, input line, map and keys.
  import { onMount } from "svelte";
  import { BADGE_MEANINGS, FILES_HELP, HELP_KEY, INPUT_VS_KEYS, KEY_ROWS, NEW_KEY_ROWS } from "./lib/keys";

  interface Props {
    /** The focused tile's box, in page coordinates (today's page). */
    area?: { left: number; top: number; width: number; height: number };
    onclose?: () => void;
    /** Which page it is drawn for: today's box over a tile, or the new page's panel. */
    frame?: "today" | "page";
  }

  let { area, onclose = () => {}, frame = "today" }: Props = $props();

  let closeButton = $state<HTMLButtonElement | undefined>();
  const rows = $derived(frame === "page" ? NEW_KEY_ROWS : KEY_ROWS);
  const groups = $derived([...new Set(rows.map((r) => r.group))]);

  onMount(() => {
    if (frame === "page") return;
    const before = document.activeElement;
    closeButton?.focus();
    return () => {
      if (before instanceof HTMLElement) before.focus();
    };
  });

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape" || e.key === HELP_KEY) {
      e.preventDefault();
      e.stopPropagation();
      onclose();
    } else if (e.key === "Tab") {
      // The close button is the only stop: keep focus inside.
      e.preventDefault();
      closeButton?.focus();
    }
  }
</script>

{#snippet content()}
  <h2>Keys</h2>
  {#each groups as group}
    <h3>{group}</h3>
    <table>
      <tbody>
        {#each rows.filter((r) => r.group === group) as row}
          <tr><th scope="row">{row.keys}</th><td>{row.does}</td></tr>
        {/each}
      </tbody>
    </table>
  {/each}

  <h2>Input line and keys mode</h2>
  <p>{INPUT_VS_KEYS}</p>

  <h2>State badges</h2>
  <table>
    <tbody>
      {#each Object.entries(BADGE_MEANINGS) as [state, meaning]}
        <tr><th scope="row" class="badge {state}">{state}</th><td>{meaning}</td></tr>
      {/each}
    </tbody>
  </table>

  <h2>Files</h2>
  <ul>
    {#each FILES_HELP as line}
      <li>{line}</li>
    {/each}
  </ul>
{/snippet}

{#if frame === "page"}
  <div class="page" aria-label="wayfarer help">{@render content()}</div>
{:else if area}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class="backdrop"
    data-testid="help-backdrop"
    style:left="{area.left}px"
    style:top="{area.top}px"
    style:width="{area.width}px"
    style:height="{area.height}px"
    onclick={onclose}
  >
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      class="box"
      role="dialog"
      aria-modal="true"
      aria-label="wayfarer help"
      tabindex="-1"
      {onkeydown}
      onclick={(e) => e.stopPropagation()}
    >
      <div class="title">
        <span>╔═ wayfarer help ═╗</span>
        <button bind:this={closeButton} onclick={onclose}>Esc</button>
      </div>
      {@render content()}
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    display: flex;
    align-items: stretch;
    justify-content: center;
    background: var(--scrim);
    z-index: 10;
  }
  .box {
    box-sizing: border-box;
    width: min(100%, 84ch);
    margin: 4px;
    padding: 0 1ch 1ch;
    overflow: auto;
    color: var(--text);
    background: var(--surface-overlay);
    border: var(--border-panel) var(--line-strong);
    line-height: var(--leading);
    outline: none;
    border-radius: var(--radius);
  }
  /* The new page's panel: its frame has the title and the close button. */
  .page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 16px 16px;
  }
  .page table {
    width: 100%;
  }
  .page th {
    width: 32%;
    white-space: normal;
  }
  .page tr + tr th,
  .page tr + tr td {
    border-top: 1px solid var(--line);
  }
  .page h2 {
    font-family: var(--font-display);
    font-weight: 700;
  }
  .title {
    display: flex;
    justify-content: space-between;
    color: var(--emphasis);
  }
  h2,
  h3 {
    margin: 1em 0 0;
    font: inherit;
    color: var(--accent);
  }
  h3 {
    color: var(--emphasis);
  }
  table {
    border-collapse: collapse;
  }
  th {
    padding-right: 2ch;
    text-align: left;
    font-weight: normal;
    color: var(--text-strong);
    vertical-align: top;
    white-space: nowrap;
  }
  td {
    vertical-align: top;
  }
  p,
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  button {
    font: inherit;
    color: var(--text-on-raised);
    background: var(--surface-raised);
    border: none;
    cursor: pointer;
    border-radius: var(--radius-small);
  }
  th.badge {
    padding: 0 1ch;
    color: var(--text-on-raised);
    background: var(--surface-raised);
  }
  th.badge.connecting {
    background: var(--conn-connecting);
    color: var(--text-on-fill);
  }
  th.badge.connected {
    background: var(--conn-connected);
    color: var(--text-on-fill);
  }
  th.badge.logon {
    background: var(--conn-logon);
    color: var(--text-on-fill);
  }
  th.badge.menu {
    background: var(--conn-menu);
    color: var(--text-on-fill);
  }
  th.badge.realm {
    background: var(--state-good);
    color: var(--text-on-fill);
  }
  th.badge.lost {
    background: var(--state-danger);
    color: var(--text-on-fill);
  }
  th.badge.closed {
    background: var(--state-off);
    color: var(--text);
  }
</style>
