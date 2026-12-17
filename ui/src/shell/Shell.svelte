<script lang="ts">
  // The page's frame (C-166): a bar on top, an optional column on the left (the new page's
  // roster) and the body. It owns layout only: the state, the gateway connection and the keys
  // stay in App.svelte. Both pages render through it, so switching between them keeps the body
  // (the tiles and their terminals) mounted: nobody is logged off and no scrollback is lost.
  import type { Snippet } from "svelte";

  let { bar, side, children }: { bar: Snippet; side?: Snippet; children: Snippet } = $props();
</script>

<main>
  {@render bar()}
  <div class="row">
    {#if side}
      <nav class="side" aria-label="Characters">{@render side()}</nav>
    {/if}
    <div class="column">{@render children()}</div>
  </div>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  .row {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .side {
    flex: 0 0 auto;
    width: 210px;
    min-height: 0;
    overflow-y: auto;
    color: var(--text);
    background: var(--surface-panel);
    border-right: var(--border-panel) var(--line);
    font-family: var(--font-ui);
    font-size: var(--size-text);
  }
  .column {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
</style>
