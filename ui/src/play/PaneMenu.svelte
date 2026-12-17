<script lang="ts">
  // The pane's `⋯` menu (C-168, docs/web-ui.md "The pane's controls"): the server's address at
  // the top, today's errand menu (each greyed when it cannot run), Sysop goto and its towns, Log
  // off, Show alone, Minimise and Help. It draws `paneMenu`'s items; the header acts on a pick.
  import type { PaneMenuItem, PaneSend } from "../lib/bot";

  let {
    items,
    onpick,
  }: {
    items: PaneMenuItem[];
    /** An item (or a town of Sysop goto, with its sends) was picked: the menu closes. */
    onpick: (item: PaneMenuItem, sends: PaneSend[]) => void;
  } = $props();

  let gotoOpen = $state(false);
</script>

<ul class="menu" role="menu" aria-label="More">
  {#each items as item (item.kind + item.label)}
    {#if item.kind === "server"}
      <li role="none" class="server" title={item.title}>{item.label}</li>
    {:else if item.kind === "sysop"}
      <li role="none" class="sep">
        <button
          role="menuitem"
          aria-expanded={gotoOpen}
          title={item.title}
          onclick={(e) => {
            e.stopPropagation();
            gotoOpen = !gotoOpen;
          }}><span>{item.label}</span><span>{gotoOpen ? "▾" : "▸"}</span></button
        >
      </li>
      {#if gotoOpen}
        {#each item.towns ?? [] as t (t.label)}
          <li role="none">
            <button
              role="menuitem"
              class="town"
              title={item.title}
              onclick={(e) => {
                e.stopPropagation();
                gotoOpen = false;
                onpick(item, t.sends);
              }}>{t.label}</button
            >
          </li>
        {/each}
      {/if}
    {:else}
      <li role="none" class:sep={item.kind === "log_off"}>
        <button
          role="menuitem"
          disabled={item.disabled}
          title={item.title}
          onclick={(e) => {
            e.stopPropagation();
            onpick(item, item.sends);
          }}><span>{item.label}</span>{#if item.key}<kbd>{item.key}</kbd>{/if}</button
        >
      </li>
    {/if}
  {/each}
</ul>

<style>
  ul.menu {
    position: absolute;
    right: 8px;
    top: 100%;
    z-index: 20;
    min-width: 200px;
    margin: 0;
    padding: 4px;
    list-style: none;
    font-family: var(--font-ui);
    background: var(--surface-overlay);
    border: var(--border-panel) var(--line-strong);
    border-radius: var(--radius);
  }
  li.server {
    padding: 2px 8px;
    font-size: var(--size-small);
    color: var(--text-dim);
  }
  li.sep {
    border-top: var(--border-panel) var(--line);
    margin-top: 2px;
    padding-top: 2px;
  }
  button {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    width: 100%;
    text-align: left;
    font: inherit;
    font-size: var(--size-text);
    color: var(--text);
    background: transparent;
    border: var(--border-panel) transparent;
    border-radius: var(--radius-small);
    padding: 1px 8px;
    cursor: pointer;
  }
  button:hover:not(:disabled) {
    background: var(--surface-hover);
  }
  button:disabled {
    color: var(--text-dim);
    cursor: default;
  }
  button.town {
    padding-left: 24px;
  }
  kbd {
    font: inherit;
    font-size: var(--size-small);
    color: var(--text-dim);
  }
</style>
