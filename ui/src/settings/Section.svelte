<script lang="ts">
  // A section of the settings view (C-174): its title, its summary in plain words, the rulers
  // that hold its lines, and its settings two to a line, so that it fits one screen.
  import type { Snippet } from "svelte";
  import Ruler from "./Ruler.svelte";
  import type { Ruler as RulerSpec, SectionItem } from "../lib/settings";
  import type { SettingRow } from "../proto";

  let {
    title,
    blurb,
    summary,
    rulers = [],
    rows,
    layer = "character",
    owner,
    items,
    empty,
    onset,
    item,
    children,
  }: {
    title: string;
    blurb: string;
    summary: string[];
    rulers?: RulerSpec[];
    /** Every row, for the rulers. */
    rows: SettingRow[];
    /** The file being edited, for the rulers' limits. */
    layer?: string;
    /** Whose settings these are, for the rulers. */
    owner?: string;
    items: SectionItem[];
    /** What to say when nothing shows. */
    empty: string;
    /** A ruler's mark moved. */
    onset: (key: string, value: number) => void;
    item: Snippet<[SectionItem]>;
    /** Anything below the grid (the monster rules list). */
    children?: Snippet;
  } = $props();
</script>

<section class="section" aria-label={title}>
  <header>
    <h2>{title}</h2>
    <span class="blurb">{blurb}</span>
  </header>
  {#if summary.length > 0}
    <p class="summary" aria-label="In plain words">{summary.join(" ")}</p>
  {/if}
  {#if rulers.length > 0}
    <div class="rulers" class:one={rulers.length === 1}>
      {#each rulers as r (r.id)}
        <Ruler ruler={r} {rows} {layer} {owner} {onset} />
      {/each}
    </div>
  {/if}
  {#if items.length > 0}
    <div class="grid">
      {#each items as it (it.kind === "row" ? it.row.key : it.id)}
        {@render item(it)}
      {/each}
    </div>
  {:else if !children}
    <p class="empty">{empty}</p>
  {/if}
  {@render children?.()}
</section>

<style>
  .section {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 14px;
  }
  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-variant: small-caps;
    letter-spacing: 0.06em;
    font-size: 20px;
    color: var(--text-strong);
  }
  .blurb {
    color: var(--text-dim);
  }
  .summary {
    margin: 0;
    color: var(--text);
  }
  .rulers {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 14px;
  }
  .rulers.one {
    grid-template-columns: minmax(0, 1fr);
  }
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 8px 14px;
  }
  .empty {
    color: var(--text-dim);
    margin: 0;
  }
</style>
