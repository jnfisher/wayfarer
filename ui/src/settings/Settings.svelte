<script lang="ts">
  // The settings view (C-174, docs/web-ui.md "The settings"): the same settings and files as
  // today's form, by what the player is trying to do. Eight sections, each one screen; the HP
  // and mana lines on rulers; a search across all of them; Essentials or All; "only what's set
  // here"; which file is edited and where each value comes from, with reset; a summary in plain
  // words. Saving, refusals and reloads are today's: a change goes as soon as it is made, the
  // brain checks it and answers with the form again.
  import { untrack } from "svelte";
  import Section from "./Section.svelte";
  import Row from "./Row.svelte";
  import Extra from "./Extra.svelte";
  import MonsterRules from "../MonsterRules.svelte";
  import {
    LAYERS,
    SECTIONS,
    SECTION_RULERS,
    crossing,
    isOwn,
    resetChange,
    searchRows,
    sectionCounts,
    sectionItems,
    sectionSummary,
    blessingLines,
    partyLines,
    type Extra as ExtraSpec,
    type SectionId,
    type SectionItem,
    type SettingsMessage,
    type Shown,
  } from "../lib/settings";
  import type { Blessings, CharacterState, CollectItem, PartyStatus, MonsterRuleKind, SessionInfo, SettingChange, SettingRow } from "../proto";

  let {
    sessions,
    focusedId,
    characters,
    settings,
    attached,
    offline = null,
    section = $bindable("staying_alive"),
    onfocus,
    onrequest,
    onsave,
    onrule,
    onattackspell,
    onareaspell,
    oncollect,
    blessings,
    parties,
    onpanel,
  }: {
    sessions: SessionInfo[];
    focusedId: string | undefined;
    characters: Record<string, CharacterState> | null;
    /** The brain's last `settings` per session. */
    settings: Record<string, SettingsMessage>;
    attached: boolean | null;
    offline?: string | null;
    /** The section shown. */
    section?: SectionId;
    /** Show another character's settings: focus it. */
    onfocus: (id: string) => void;
    /** Ask for the settings, with the values of a layer's file (`character`, `server`, `mine`). */
    onrequest: (session: string, layer: string) => void;
    /** Change the file of a layer. */
    onsave: (session: string, layer: string, changes: SettingChange[]) => void;
    onrule: (session: string, pattern: string, rule: MonsterRuleKind | null) => void;
    onattackspell: (session: string, spell: string | null) => void;
    onareaspell: (session: string, spell: string | null) => void;
    oncollect: (session: string, items: CollectItem[]) => void;
    /** The brain's last `blessings` and `parties`: shown under their sections, changed in their panels. */
    blessings?: Blessings[];
    parties?: PartyStatus[];
    /** Open the Blessings or Parties panel. */
    onpanel?: (panel: "blessings" | "parties") => void;
  } = $props();
  const nameOf = (id: string) => sessions.find((s) => s.id === id)?.name ?? id;
  const blessed = $derived(blessingLines(blessings?.find((b) => b.session === focusedId)));
  const party = $derived(focusedId ? partyLines(parties, focusedId, nameOf) : undefined);

  /** The file being edited. */
  let layer = $state<string>("character");
  let shownTier = $state<Shown>("all");
  let onlySet = $state(false);
  let query = $state("");
  /** Number boxes whose text is not a whole number in range. */
  let bad = $state<Record<string, boolean>>({});
  /** Changes not sent because they would cross another line, and why. */
  let why = $state<Record<string, string>>({});

  const session = $derived(sessions.find((s) => s.id === focusedId));
  // Asked for when the view opens, when the character changes and when the brain attaches;
  // reading the answer or the layer here would ask again on every answer.
  const target = $derived(attached && focusedId ? focusedId : undefined);
  $effect(() => {
    const id = target;
    if (!id) return;
    untrack(() => {
      bad = {};
      why = {};
      onrequest(id, layer);
    });
  });

  /** The answer for the file being edited: one for another file is not shown as this one's. */
  const answer = $derived(focusedId && settings[focusedId]?.layer === layer ? settings[focusedId] : undefined);
  const rows = $derived(answer?.rows ?? []);
  const file = $derived(answer?.files.find((f) => f.layer === layer));
  // A reason a change was not sent is about the lines as they were: new rows clear it.
  $effect(() => {
    void rows;
    untrack(() => {
      if (Object.keys(why).length > 0) why = {};
    });
  });
  const setHere = $derived(rows.filter(isOwn).length);
  const counts = $derived(sectionCounts(rows, shownTier, onlySet));
  const bot = $derived(focusedId ? characters?.[focusedId]?.bot : undefined);
  const attackSpells = $derived(bot?.attack_spells ?? []);
  const areaSpells = $derived(bot?.area_spells ?? []);
  const collectItems = $derived(bot?.collect_items ?? []);
  const rules = $derived(bot?.monster_rules ?? []);
  /** The lists kept with the bot that show: the spell lists for a character that knows one, as
   * today; under "only what's set here", only those set, and only for this character's file. */
  const extras = $derived.by((): ExtraSpec["id"][] => {
    const all: [ExtraSpec["id"], boolean, boolean][] = [
      ["attack_spell", attackSpells.length > 0, bot?.attack_spell != null],
      ["area_spell", areaSpells.length > 0, bot?.area_spell != null],
      ["collect_items", true, collectItems.length > 0],
    ];
    return all.filter(([, shows, set]) => shows && (!onlySet || (layer === "character" && set))).map(([id]) => id);
  });
  const searching = $derived(query.trim().length > 0);
  const found = $derived(searchRows(rows, query, shownTier, onlySet));
  const foundExtras = $derived(found.extras.filter((e) => e.id === "monster_rules" || extras.includes(e.id)));
  const spec = $derived(SECTIONS.find((s) => s.id === section) ?? SECTIONS[0]);
  const items = $derived(sectionItems(rows, spec.id, shownTier, onlySet, extras));
  const extraNumbers = $derived({ collect: collectItems.length, rules: rules.length });
  const style = $derived(rows.find((r) => r.key === "bot.style")?.value);
  const klass = $derived(focusedId ? characters?.[focusedId]?.class : undefined);

  function pickLayer(next: string) {
    if (next === layer) return;
    layer = next;
    bad = {};
    why = {};
    if (focusedId) onrequest(focusedId, next);
  }

  function save(row: SettingRow, change: SettingChange | undefined) {
    const id = focusedId;
    if (!id) return;
    if (!change) {
      bad[row.key] = true;
      return;
    }
    if (typeof change.value === "number") {
      const reason = crossing(rows, row.key, change.value, layer);
      if (reason) {
        why[row.key] = reason;
        return;
      }
    }
    bad[row.key] = false;
    delete why[row.key];
    onsave(id, layer, [change]);
  }

  function reset(row: SettingRow) {
    if (!focusedId) return;
    bad[row.key] = false;
    delete why[row.key];
    onsave(focusedId, layer, [resetChange(row)]);
  }

  function setLine(key: string, value: number) {
    const row = rows.find((r) => r.key === key);
    if (row) save(row, { key, value });
  }

  function open(id: SectionId) {
    section = id;
    query = "";
  }

  const SOURCES: { source: string; label: string; says: () => string }[] = [
    { source: "here", label: "set here", says: () => "this file sets it; reset takes it out" },
    { source: "character", label: "this character", says: () => "the character's own file" },
    { source: "server", label: "this server", says: () => "the server's file" },
    { source: "mine", label: "my defaults", says: () => "your file for every character" },
    {
      source: "preset",
      label: "class & style",
      says: () => `the preset for ${klass ? `a ${klass}` : "the class"} playing ${typeof style === "string" ? style : "balanced"}`,
    },
    { source: "default", label: "default", says: () => "wayfarer's own value" },
  ];
</script>

{#snippet item(it: SectionItem, inSection = false)}
  {#if it.kind === "row"}
    <Row row={it.row} bad={bad[it.row.key]} why={why[it.row.key]} {inSection} onsave={save} onreset={reset} />
  {:else if focusedId}
    {@const id = focusedId}
    <Extra
      id={it.id}
      {inSection}
      {attackSpells}
      attackSpell={bot?.attack_spell ?? undefined}
      onattackspell={(s) => onattackspell(id, s)}
      {areaSpells}
      areaSpell={bot?.area_spell ?? undefined}
      onareaspell={(s) => onareaspell(id, s)}
      {collectItems}
      oncollect={(list) => oncollect(id, list)}
    />
  {/if}
{/snippet}

{#snippet sectionItem(it: SectionItem)}
  {@render item(it)}
{/snippet}

{#snippet foundItem(it: SectionItem)}
  {@render item(it, true)}
{/snippet}

<div class="settings">
  <header class="top">
    <span class="name">Settings</span>
    <div class="chips" role="tablist" aria-label="Whose settings">
      {#each sessions as s (s.id)}
        <button
          role="tab"
          class="chip"
          class:on={s.id === focusedId}
          aria-selected={s.id === focusedId}
          title="Show this character's settings (focuses it)"
          onclick={() => onfocus(s.id)}><span class="dot" data-state={s.state}></span>{s.name}</button
        >
      {/each}
    </div>
    <span class="spacer"></span>
    <label class="search">
      <span aria-hidden="true">⌕</span>
      <input
        type="search"
        placeholder="Search every setting"
        aria-label="Search every setting"
        bind:value={query}
        onkeydown={(e) => {
          if (e.key === "Escape") query = "";
        }}
      />
    </label>
    <div class="seg" role="group" aria-label="How many">
      <button class:on={shownTier === "essentials"} aria-pressed={shownTier === "essentials"} title="Only the settings most players change" onclick={() => (shownTier = "essentials")}
        >Essentials</button
      >
      <button class:on={shownTier === "all"} aria-pressed={shownTier === "all"} title="Every setting" onclick={() => (shownTier = "all")}>All</button>
    </div>
    <label class="only" title="Show only the values the file being edited sets">
      <input type="checkbox" role="switch" bind:checked={onlySet} /> Only what's set here
    </label>
  </header>
  <div class="files">
    <span class="dim">Editing</span>
    <div class="seg" role="group" aria-label="Which settings file">
      {#each LAYERS as l (l.id)}
        <button class:on={layer === l.id} aria-pressed={layer === l.id} title={l.title} onclick={() => pickLayer(l.id)}
          >{l.label[0].toUpperCase() + l.label.slice(1)}</button
        >
      {/each}
    </div>
    {#if file}
      <span class="path" title={file.path}>{file.path}</span>
      <span class="dim">{file.exists ? `${setHere} set here` : "not made yet"} · saved as you change them</span>
    {/if}
    <span class="spacer"></span>
    <span class="dim nearest">A value comes from the nearest of: this character, this server, my defaults, class and style, default</span>
  </div>

  {#if offline}
    <p class="empty">{offline}</p>
  {:else if !session}
    <p class="empty">No character.</p>
  {:else if !attached}
    <p class="empty">No brain attached: no settings.</p>
  {:else if !answer}
    <p class="empty">Asking the brain for {session.name}'s settings…</p>
  {:else}
    <div class="body">
      <nav class="sections" aria-label="Sections">
        {#each SECTIONS as s (s.id)}
          {@const c = counts[s.id]}
          <button class:on={!searching && section === s.id} aria-current={!searching && section === s.id ? "true" : undefined} onclick={() => open(s.id)}>
            <span class="label">{s.label}</span>
            {#if c.set > 0}<span class="set" title="Set in this file">{c.set}</span>{/if}
            <span class="count">{s.id === "monster_rules" ? rules.length : c.rows}</span>
          </button>
        {/each}
      </nav>
      <main class="main">
        {#if searching}
          <section class="results" aria-label="Search results">
            <header>
              <h2>Settings matching “{query.trim()}”</h2>
              <span class="dim">{found.rows.length} of {rows.length}, from every section</span>
            </header>
            {#if found.rows.length + foundExtras.length === 0}
              <p class="empty">Nothing matches. The search reads each setting's name, help and key.</p>
            {:else}
              <div class="grid">
                {#each found.rows as r (r.key)}
                  {@render foundItem({ kind: "row", row: r })}
                {/each}
                {#each foundExtras as e (e.id)}
                  {#if e.id === "monster_rules"}
                    <div class="row-link">
                      <span><b>Monster rules</b> <span class="dim">in Monster rules · {rules.length} rules</span></span>
                      <button onclick={() => open("monster_rules")}>Open</button>
                    </div>
                  {:else}
                    {@render foundItem({ kind: "extra", id: e.id })}
                  {/if}
                {/each}
              </div>
            {/if}
          </section>
        {:else if spec.id === "monster_rules"}
          <Section
            title={spec.label}
            blurb={spec.blurb}
            summary={sectionSummary(spec.id, rows, extraNumbers)}
            {rows}
            items={[]}
            empty=""
            onset={setLine}
            item={sectionItem}
          >
            {#if onlySet}
              <p class="dim">The monster rules are kept with the bot, not in a settings file.</p>
            {/if}
            <div class="rules">
              <MonsterRules {rules} onrule={(pattern, rule) => focusedId && onrule(focusedId, pattern, rule)} />
            </div>
          </Section>
        {:else}
          <Section
            title={spec.label}
            blurb={spec.blurb}
            summary={sectionSummary(spec.id, rows, extraNumbers)}
            rulers={onlySet ? [] : (SECTION_RULERS[spec.id] ?? [])}
            {rows}
            {layer}
            owner={focusedId}
            {items}
            empty={onlySet ? "This file sets nothing in this section." : "No essential setting here: All shows the rest."}
            onset={setLine}
            item={sectionItem}
          >
            {#if spec.id === "healing" && !onlySet}
              <div class="kept">
                <div class="kept-head">
                  <b>Blessings it keeps up</b>
                  <button onclick={() => onpanel?.("blessings")} title="Tick the blessings each character keeps up (Alt+B)"
                    >Change in Blessings · Alt+B</button
                  >
                </div>
                {#if blessings === undefined}
                  <p class="dim">Not known yet.</p>
                {:else if blessed.length === 0}
                  <p class="dim">None ticked.</p>
                {:else}
                  <ul>
                    {#each blessed as line (line)}<li>{line}</li>{/each}
                  </ul>
                {/if}
              </div>
            {:else if spec.id === "party" && !onlySet}
              <div class="kept">
                <div class="kept-head">
                  <b>Its party</b>
                  <button onclick={() => onpanel?.("parties")} title="Make parties, leaders, guards (Alt+P)"
                    >Change in Parties · Alt+P</button
                  >
                </div>
                {#if parties === undefined}
                  <p class="dim">Not known yet.</p>
                {:else if !party}
                  <p class="dim">In no party.</p>
                {:else}
                  <ul>
                    {#each party as line (line)}<li>{line}</li>{/each}
                  </ul>
                {/if}
              </div>
            {/if}
          </Section>
        {/if}
      </main>
      <aside class="side">
        <h3>{session.name}, in plain words</h3>
        {#each SECTIONS.filter((s) => s.id !== "monster_rules") as s (s.id)}
          {@const words = sectionSummary(s.id, rows, extraNumbers).slice(0, 1)}
          {#if words.length > 0}
            <button class="plain" class:on={!searching && section === s.id} title={`Open ${s.label}`} onclick={() => open(s.id)}
              ><b>{s.label}.</b> {words.join(" ")}</button
            >
          {/if}
        {/each}
        <h3>Where a value comes from</h3>
        <dl>
          {#each SOURCES as s (s.source)}
            <dt data-source={s.source}>{s.label}</dt>
            <dd>{s.says()}</dd>
          {/each}
        </dl>
        <p class="dim small">Hover a setting for its whole help, its MegaMud name and its key.</p>
      </aside>
    </div>
  {/if}
</div>

<style>
  .settings {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--surface-page);
    color: var(--text);
    font-family: var(--font-ui);
    font-size: var(--size-text);
  }
  .top,
  .files {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 16px;
    border-bottom: var(--border-panel) var(--line);
    min-width: 0;
  }
  .name {
    font-family: var(--font-display);
    font-variant: small-caps;
    font-weight: 700;
    letter-spacing: 0.06em;
    font-size: 18px;
    color: var(--emphasis);
  }
  .chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .chip {
    display: flex;
    align-items: center;
    gap: 6px;
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    color: var(--text);
    font: inherit;
    padding: 2px 10px;
    cursor: pointer;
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
  .dot[data-state="connecting"] {
    background: var(--state-warning);
  }
  .spacer {
    flex: 1;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 6px;
    background: var(--surface-inset);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    padding: 3px 10px;
    color: var(--text-dim);
    width: 240px;
  }
  .search input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    color: var(--text-strong);
    font: inherit;
    outline: none;
  }
  .seg {
    display: flex;
    padding: 2px;
    gap: 2px;
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
  }
  .seg button {
    background: none;
    border: none;
    color: var(--text);
    font: inherit;
    padding: 2px 10px;
    border-radius: var(--radius-small);
    cursor: pointer;
  }
  .seg button.on {
    background: var(--surface-raised);
    color: var(--text-strong);
    font-weight: 600;
  }
  .only {
    display: flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }
  .only input {
    accent-color: var(--accent);
  }
  .path {
    font-family: var(--font-mono);
    font-size: var(--size-small);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 40ch;
  }
  .dim {
    color: var(--text-dim);
  }
  .nearest {
    font-size: var(--size-small);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .empty {
    color: var(--text-dim);
    margin: 1em 16px;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr) 270px;
  }
  .sections {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px 8px;
    border-right: var(--border-panel) var(--line);
    overflow-y: auto;
  }
  .sections button {
    display: flex;
    align-items: center;
    gap: 6px;
    text-align: left;
    background: none;
    border: none;
    border-left: 3px solid transparent;
    color: var(--text);
    font: inherit;
    padding: 6px 10px;
    border-radius: var(--radius-small);
    cursor: pointer;
  }
  .sections button:hover {
    background: var(--surface-hover);
  }
  .sections button.on {
    background: var(--surface-raised);
    border-left-color: var(--accent);
    color: var(--text-strong);
    font-weight: 600;
  }
  .sections .label {
    flex: 1;
  }
  .sections .set {
    font-size: var(--size-small);
    color: var(--accent);
    border: 1px solid var(--accent);
    border-radius: var(--radius);
    padding: 0 6px;
  }
  .sections .count {
    font-size: var(--size-small);
    color: var(--text-dim);
    min-width: 2ch;
    text-align: right;
  }
  .main {
    overflow-y: auto;
    padding: 14px 18px;
    min-width: 0;
  }
  .results {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .results header {
    display: flex;
    align-items: baseline;
    gap: 14px;
  }
  .results h2 {
    margin: 0;
    font-family: var(--font-display);
    font-variant: small-caps;
    letter-spacing: 0.06em;
    font-size: 20px;
    color: var(--text-strong);
  }
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 8px 14px;
  }
  .row-link {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 48px;
    box-sizing: border-box;
    padding: 4px 12px;
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
  }
  .row-link button,
  .rules :global(button),
  .rules :global(select),
  .rules :global(input) {
    font: inherit;
    color: var(--text);
    background: var(--surface-inset);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
  }
  .rules {
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    padding: 8px 12px;
  }
  .side {
    border-left: var(--border-panel) var(--line);
    padding: 14px 16px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .side h3 {
    margin: 4px 0 0;
    font-size: var(--size-text);
    color: var(--text-strong);
  }
  .plain {
    font-size: var(--size-small);
    text-align: left;
    background: none;
    border: none;
    border-left: 2px solid transparent;
    padding: 0 0 0 8px;
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
  .plain.on {
    border-left-color: var(--accent);
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 12px;
    margin: 0;
    font-size: var(--size-small);
  }
  dt {
    font-weight: 600;
  }
  dt[data-source="here"] {
    color: var(--accent);
  }
  dt[data-source="server"] {
    color: var(--state-warning);
  }
  dt[data-source="mine"],
  dt[data-source="preset"] {
    color: var(--state-mana);
  }
  dt[data-source="character"],
  dt[data-source="default"] {
    color: var(--text-dim);
  }
  dd {
    margin: 0;
    color: var(--text-dim);
  }
  .small {
    font-size: var(--size-small);
    margin: 0;
  }
  .kept {
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    background: var(--surface-panel);
    padding: 8px 12px;
  }
  .kept-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .kept-head button {
    font: inherit;
    font-size: var(--size-small);
    color: var(--accent);
    background: transparent;
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    padding: 1px 8px;
    cursor: pointer;
  }
  .kept ul {
    margin: 6px 0 0;
    padding-left: 18px;
  }
</style>
