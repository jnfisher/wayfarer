<script lang="ts">
  // The lists kept with the bot, not in a settings file, where they belong in the settings view
  // (C-174): the attack spell and the area spell under Fighting, collect items under Coins and
  // items. Each says "this character", as today's form does (docs/web-ui.md "The settings").
  import { EXTRAS, sectionLabel, type Extra } from "../lib/settings";
  import type { AttackSpellOption, CollectItem } from "../proto";

  let {
    id,
    inSection = false,
    attackSpells = [],
    attackSpell,
    onattackspell,
    areaSpells = [],
    areaSpell,
    onareaspell,
    collectItems = [],
    oncollect,
  }: {
    id: Extra["id"];
    /** Say which section it is in (search results). */
    inSection?: boolean;
    attackSpells?: AttackSpellOption[];
    attackSpell?: string;
    onattackspell: (spell: string | null) => void;
    areaSpells?: AttackSpellOption[];
    areaSpell?: string;
    onareaspell: (spell: string | null) => void;
    collectItems?: CollectItem[];
    oncollect: (items: CollectItem[]) => void;
  } = $props();

  const extra = $derived(EXTRAS.find((e) => e.id === id)!);
  const spells = $derived(id === "attack_spell" ? attackSpells : areaSpells);
  const chosen = $derived(id === "attack_spell" ? attackSpell : areaSpell);
  const set = $derived(id === "collect_items" ? collectItems.length > 0 : chosen !== undefined);

  let collectName = $state("");
  let collectCount = $state(1);

  function addCollect() {
    const name = collectName.trim();
    if (!name || collectCount < 1) return;
    const rest = collectItems.filter((c) => c.name.toLowerCase() !== name.toLowerCase());
    oncollect([...rest, { name, count: Math.floor(collectCount) }]);
    collectName = "";
    collectCount = 1;
  }

  function setCount(name: string, count: number) {
    if (!Number.isFinite(count)) return;
    const n = Math.max(0, Math.floor(count));
    oncollect(collectItems.flatMap((c) => (c.name === name ? (n > 0 ? [{ name, count: n }] : []) : [c])));
  }
</script>

<div class="row" class:own={set} class:wide={id === "collect_items"} data-key={id} title={extra.help}>
  <div class="words">
    <div class="head">
      <label class="label" for={`set-${id}`}>{extra.label}</label>
      <span class="badge" title="Kept with the bot, for this character">this character</span>
      {#if inSection}<span class="where">in {sectionLabel(extra.section)}</span>{/if}
    </div>
    <div class="help">{extra.help}</div>
  </div>
  <div class="control">
    {#if id === "collect_items"}
      <span class="collect">
        {#each collectItems as c (c.name)}
          <span class="item">
            <span>{c.name}</span>
            <input
              type="number"
              min="0"
              max="999"
              aria-label={`how many ${c.name}`}
              value={c.count}
              onchange={(e) => setCount(c.name, e.currentTarget.valueAsNumber)}
            />
            <button aria-label={`stop collecting ${c.name}`} title="Stop collecting it" onclick={() => setCount(c.name, 0)}>×</button>
          </span>
        {/each}
        <form
          class="item"
          onsubmit={(e) => {
            e.preventDefault();
            addCollect();
          }}
        >
          <input id="set-collect_items" type="text" placeholder="item name" aria-label="item to collect" bind:value={collectName} />
          <input type="number" min="1" max="999" aria-label="how many to collect" bind:value={collectCount} />
          <button type="submit" disabled={!collectName.trim()}>add</button>
        </form>
      </span>
    {:else if spells.length === 0}
      <span class="none">{id === "attack_spell" ? "knows no attack spell" : "knows no area spell"}</span>
    {:else}
      <select
        id={`set-${id}`}
        value={chosen ?? ""}
        onchange={(e) => (id === "attack_spell" ? onattackspell : onareaspell)(e.currentTarget.value || null)}
      >
        <option value="">auto, the strongest</option>
        {#each spells as sp (sp.short)}
          <option value={sp.short}>{sp.name} ({sp.short}, {sp.mana} mana)</option>
        {/each}
      </select>
    {/if}
  </div>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    min-height: 48px;
    box-sizing: border-box;
    padding: 4px 12px;
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-left: 3px solid transparent;
    border-radius: var(--radius);
  }
  .row.own {
    border-left-color: var(--accent);
  }
  .row.wide {
    grid-column: 1 / -1;
  }
  .words {
    flex: 1;
    min-width: 0;
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 8px;
    white-space: nowrap;
  }
  .label {
    color: var(--text-strong);
    font-weight: 600;
  }
  .badge,
  .where,
  .none {
    font-size: var(--size-small);
    color: var(--text-dim);
  }
  .row.own .badge {
    color: var(--accent);
    font-weight: 600;
  }
  .help {
    font-size: var(--size-small);
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .control {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .collect {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    justify-content: flex-end;
    max-width: 640px;
  }
  .item {
    display: flex;
    gap: 4px;
    align-items: center;
  }
  input,
  select,
  button {
    font: inherit;
    color: var(--text);
    background: var(--surface-inset);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    padding: 2px 4px;
  }
  input[type="number"] {
    width: 4em;
  }
  button {
    cursor: pointer;
  }
</style>
