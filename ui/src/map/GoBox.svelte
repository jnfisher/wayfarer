<script lang="ts" module>
  /** The last Alt+G a go box answered, kept while the panel is unmounted (another tab). */
  let handledGo = 0;
</script>

<script lang="ts">
  // The go box (docs/web-ui.md "The map", "Go to"), shared by today's map panel and the new one
  // (C-171): the field, the recent places while nothing is typed, and what the brain found.
  // It walks, looks and stages rooms through its callbacks; the panel around it draws the map.
  import { untrack, type Snippet } from "svelte";
  import { agoText } from "../lib/map";
  import { FIND_DEBOUNCE_MS, goRows, MIN_QUERY, moveChoice, type FoundMessage, type GoRow } from "../lib/goto";
  import type { CharacterState, FoundRoom, Place, RoomKey, SessionInfo } from "../proto";

  interface Props {
    session: SessionInfo | undefined;
    character: CharacterState | undefined;
    /** The brain's last `found` for it. */
    found?: FoundMessage;
    /** Find rooms, places and monsters by part of a name. */
    onfind?: (session: string, query: string) => void;
    /** Walk there; `stopShort` false walks into a boss lair (left out: the brain's default). */
    onwalk: (session: string, map: number, room: number, stopShort?: boolean) => void;
    /** Show the map around a room, route or no route, however far. */
    onlook?: (room: RoomKey) => void;
    /** A row was chosen (the arrows, a click): the map may centre on its room. */
    onchoose?: (room: FoundRoom | undefined) => void;
    /** Bumped by Alt+G: open the list and focus the box. */
    goAsked?: number;
    /** Why the character's own walks are off (it follows a leader), or null. */
    locked?: string | null;
    /** The loop picked in the loops list, which a row's "add to loop" adds to. */
    base?: { name: string } | null;
    onstage?: (row: GoRow) => void;
    /** More on the field's line, after the box (today's "fight on the way"). */
    extra?: Snippet;
    placeholder?: string;
  }

  let {
    session,
    character,
    found,
    onfind,
    onwalk,
    onlook,
    onchoose,
    goAsked = 0,
    locked = null,
    base = null,
    onstage,
    extra,
    placeholder = "part of a name (woo, chief) or map:room (1:1217)",
  }: Props = $props();

  // The list open or not, what is typed, the row chosen, the results opened onto their rooms,
  // and the boss-lair rows whose "stop short" was unticked.
  let goOpen = $state(false);
  let query = $state("");
  let chosen = $state(-1);
  let expanded = $state.raw<Set<number>>(new Set());
  let walkIn = $state.raw<Set<string>>(new Set());
  /** The no-route rows whose reason is shown (by row id). */
  let whyOpen = $state.raw<Set<string>>(new Set());
  let goInput = $state<HTMLInputElement>();
  let findTimer: ReturnType<typeof setTimeout> | undefined;

  const results = $derived(
    query.trim().length >= MIN_QUERY && found && found.session === session?.id ? found.results : [],
  );
  const rows = $derived(goRows(results, expanded));

  // Other results shown: the first row chosen, nothing opened or unticked.
  $effect(() => {
    void results;
    untrack(() => {
      chosen = rows.length > 0 ? 0 : -1;
      expanded = new Set();
      walkIn = new Set();
      whyOpen = new Set();
    });
  });

  // Alt+G: open the list and put the cursor in the box.
  $effect(() => {
    if (goAsked <= handledGo) return;
    handledGo = goAsked;
    untrack(() => {
      goOpen = true;
    });
    queueMicrotask(() => goInput?.focus());
  });

  function toggleGo() {
    goOpen = !goOpen;
    if (goOpen) queueMicrotask(() => goInput?.focus());
  }

  function oninput() {
    goOpen = true;
    clearTimeout(findTimer);
    const q = query.trim();
    if (!session || q.length < MIN_QUERY) return;
    const id = session.id;
    findTimer = setTimeout(() => onfind?.(id, q), FIND_DEBOUNCE_MS);
  }

  function choose(i: number) {
    chosen = i;
    onchoose?.(rows[i]?.room);
  }

  function go(row: GoRow | undefined) {
    const r = row?.room;
    if (!r || !session || locked) return;
    onwalk(session.id, r.map, r.room, r.boss ? !walkIn.has(row.id) : undefined);
  }

  function look(room: RoomKey | undefined) {
    if (room) onlook?.(room);
  }

  function toggleOpen(i: number) {
    const next = new Set(expanded);
    if (!next.delete(i)) next.add(i);
    expanded = next;
  }

  function toggleWhy(id: string) {
    const next = new Set(whyOpen);
    if (!next.delete(id)) next.add(id);
    whyOpen = next;
  }

  function toggleShort(id: string) {
    const next = new Set(walkIn);
    if (!next.delete(id)) next.add(id);
    walkIn = next;
  }

  /** Where the character died, fled and stopped, newest first. */
  const places = $derived(character?.places ?? []);
  function placeText(p: Place): string {
    const what = p.kind === "death" ? "died" : p.kind === "flee" ? "fled" : "stopped";
    const more = p.detail ? ` (${p.detail})` : "";
    return `${what} ${agoText(p.at)}: ${p.name || "?"} ${p.map}:${p.room}${more}`;
  }
  function goPlace(p: Place) {
    if (session && !locked) onwalk(session.id, p.map, p.room);
  }

  function ongokeydown(e: KeyboardEvent) {
    // Nothing typed: the keys work on the recent places.
    const recent = query.trim().length === 0 && places.length > 0;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (recent) chosen = Math.max(0, Math.min(places.length - 1, chosen + (e.key === "ArrowDown" ? 1 : -1)));
      else choose(moveChoice(rows, chosen, e.key === "ArrowDown" ? 1 : -1));
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (recent) goPlace(places[Math.max(chosen, 0)]);
      else go(rows[chosen] ?? rows[0]);
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      clearTimeout(findTimer);
      if (query) query = "";
      else goOpen = false;
    }
  }

  /** The go list has something to show: the recent places, or what was found. */
  const goListed = $derived(goOpen && (query.trim().length === 0 ? places.length > 0 : query.trim().length >= MIN_QUERY));

  // Another character: what is typed stays, and the brain is asked again for it, since a find
  // answer is the session's own and the list shows only the current one's.
  let lastSession: string | undefined;
  $effect(() => {
    const id = session?.id;
    if (id === lastSession) return;
    lastSession = id;
    if (!id) return;
    untrack(() => {
      const q = query.trim();
      if (q.length >= MIN_QUERY) {
        clearTimeout(findTimer);
        onfind?.(id, q);
      }
    });
  });
</script>

<div class="field">
  <label title="Go to a room, a place or a monster by name (Alt+G)"
    ><span class="name">Go</span><input
      bind:this={goInput}
      bind:value={query}
      {oninput}
      onfocus={() => (goOpen = true)}
      onkeydown={ongokeydown}
      {placeholder}
      aria-label="Go to"
      spellcheck="false"
      autocomplete="off"
    /></label
  >
  {@render extra?.()}
  <button class="toggle" aria-label="Go list" aria-expanded={goOpen} onclick={toggleGo}>{goOpen ? "▾" : "▸"}</button>
</div>
{#if goListed && session}
  <div class="go" aria-label="Go to">
    {#if query.trim().length === 0 && places.length > 0}
      <!-- Nothing typed: where the character died, fled and stopped, newest first. -->
      <ul aria-label="Recent places">
        {#each places as p, i (`${p.at}:${p.kind}:${p.map}:${p.room}`)}
          <li class:on={chosen === i}>
            <button class="row" aria-pressed={chosen === i} onclick={() => (chosen = i)} ondblclick={() => goPlace(p)}
              >{placeText(p)}</button
            >
            {#if chosen === i}
              <button class="look" aria-label="Show on the map" title="Show this room on the map, without walking" onclick={() => look({ map: p.map, room: p.room })}
                >◉</button
              >
              <button class="walk" disabled={!!locked} title={locked ?? undefined} onclick={() => goPlace(p)}>go</button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    {#if query.trim().length >= MIN_QUERY}
      {#if !found || found.session !== session.id || found.query !== query.trim()}
        {#if rows.length === 0}<p class="dim">Asking the brain…</p>{/if}
      {:else if rows.length === 0}
        <p class="dim">Nothing by that name.</p>
      {/if}
      {#if rows.length > 0}
        <ul aria-label="Found">
          {#each rows as row, i (row.id)}
            <li class:sub={row.sub} class:on={chosen === i} class:none={!row.room}>
              {#if row.expandable}
                <button
                  class="open"
                  aria-label={expanded.has(row.result) ? "Close the rooms" : "Open the rooms"}
                  aria-expanded={expanded.has(row.result)}
                  onclick={() => toggleOpen(row.result)}>{expanded.has(row.result) ? "▾" : "▸"}</button
                >
              {/if}
              <button class="row" aria-pressed={chosen === i} onclick={() => choose(i)} ondblclick={() => go(row)}
                >{row.text}</button
              >
              {#if row.room?.boss}
                <label title="Stop in the room before the lair, to look before going in">
                  <input type="checkbox" checked={!walkIn.has(row.id)} onchange={() => toggleShort(row.id)} /> stop short
                </label>
              {/if}
              {#if row.why}
                <button
                  class="why"
                  aria-label="Why no route"
                  aria-expanded={whyOpen.has(row.id)}
                  title="Why the brain has no way there"
                  onclick={() => toggleWhy(row.id)}>?</button
                >
              {/if}
              {#if chosen === i && row.look}
                <button
                  class="look"
                  aria-label="Show on the map"
                  title="Show this room on the map, without walking: route or no route, however far"
                  onclick={() => look(row.look)}>◉</button
                >
              {/if}
              {#if row.why && whyOpen.has(row.id)}
                <div class="whytext">no route: {row.why}</div>
              {/if}
              {#if chosen === i && row.room}
                <button class="walk" disabled={!!locked} title={locked ?? undefined} onclick={() => go(row)}>go</button>
                {#if base}
                  <button class="walk" onclick={() => onstage?.(row)} title={`Put this room in a loop made from ${base.name}`}
                    >add to loop</button
                  >
                {/if}
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .go {
    padding: 2px 1ch;
    max-height: 40%;
    overflow-y: auto;
    border-bottom: 1px solid var(--line);
  }
  .field {
    display: flex;
    align-items: center;
    gap: 1ch;
    padding: 2px 1ch;
  }
  .field > label {
    flex: 1;
    min-width: 0;
  }
  .field .name {
    flex: none;
    width: 4ch;
    color: var(--text);
  }
  .field input {
    flex: 1;
    min-width: 0;
    box-sizing: border-box;
    font: inherit;
    color: var(--text-strong);
    background: var(--surface-inset);
    border: 1px solid var(--line);
    border-radius: var(--radius-small);
  }
  .field .toggle {
    flex: none;
    color: var(--text);
    background: none;
    padding: 0;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 1ch;
  }
  li.sub {
    padding-left: 2ch;
  }
  p {
    margin: 0;
  }
  .row,
  .open {
    color: var(--text);
    background: none;
    padding: 0;
    text-align: left;
  }
  li.none .row {
    color: var(--text-dim);
  }
  li.on .row {
    color: var(--text-on-fill);
    background: var(--accent);
    padding: 0 1ch;
  }
  .walk {
    background: var(--state-good);
    color: var(--text-on-fill);
  }
  .look {
    background: var(--accent);
    color: var(--text-on-fill);
  }
  .why {
    background: var(--emphasis);
    color: var(--text-on-fill);
  }
  .whytext {
    flex-basis: 100%;
    padding-left: 2ch;
    color: var(--emphasis);
  }
  label {
    display: flex;
    align-items: center;
    gap: 0.5ch;
  }
  button {
    font: inherit;
    line-height: 16px;
    padding: 0 1ch;
    color: var(--text-on-raised);
    background: var(--surface-raised);
    border: none;
    cursor: pointer;
    border-radius: var(--radius-small);
  }
  button:disabled {
    color: var(--text-dim);
    cursor: default;
  }
  .dim {
    color: var(--text-dim);
  }
</style>
