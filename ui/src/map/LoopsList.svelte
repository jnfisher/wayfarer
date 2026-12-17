<script lang="ts" module>
  /** How many loops the list shows, and how long after the last ask a move of the character asks again. */
  const LOOPS_SHOWN = 12;
  const LOOPS_REFRESH_MS = 5000;
</script>

<script lang="ts">
  // The loops list (docs/web-ui.md "The map", "Loops"), shared by today's map panel and the new
  // one (C-171): find a loop, the nearest first; walk once, run, the stops' ticks, the player's
  // own loops and making one from the loop picked. The loop hovered and the one picked are the
  // panel's (bound), so its map draws them.
  import { untrack } from "svelte";
  import { insertStops, keyOf, LOOP_RADIUS, loopBase, loopText, runningTask, stopTip, type Loops, type StagedStop } from "../lib/map";
  import { FIND_DEBOUNCE_MS } from "../lib/goto";
  import type { CharacterState, GeneratedLoop, LoopStop, MegaMudLoop, RoomKey, SessionInfo } from "../proto";

  interface Props {
    session: SessionInfo | undefined;
    character: CharacterState | undefined;
    /** The brain's last `loops` for it. */
    loops?: Loops;
    /** Ask for the nearest loops, at most `limit`, those matching `query` if given (`radius`:
     * how far the generated ones are made around the character). */
    onloops?: (session: string, radius?: number, query?: string, limit?: number) => void;
    onwalkloop?: (session: string, id: string) => void;
    onrunloop?: (session: string, id: string, skip: RoomKey[]) => void;
    onsaveloop?: (session: string, name: string, base: string | undefined, stops: RoomKey[]) => void;
    ondeleteloop?: (session: string, id: string) => void;
    /** Why the character's own walks are off (it follows a leader), or null. */
    locked?: string | null;
    /** A room's name, for "from <room>". */
    roomName?: (k: RoomKey) => string | undefined;
    /** The loop hovered and the one picked: a generated loop's id, or `mm:` and a MegaMud file. */
    hoverLoop?: string | null;
    pickedLoop?: string | null;
    /** The rooms staged to go in a loop made from the picked one (from the go box or the map). */
    staged?: StagedStop[];
    /** A loop was picked (or let go): the map may show the floor of its first stop. */
    onpick?: (id: string | null) => void;
  }

  let {
    session,
    character,
    loops,
    onloops,
    onwalkloop,
    onrunloop,
    onsaveloop,
    ondeleteloop,
    locked = null,
    roomName = () => undefined,
    hoverLoop = $bindable(null),
    pickedLoop = $bindable(null),
    staged = $bindable([]),
    onpick,
  }: Props = $props();

  let loopsOpen = $state(false);
  const position = $derived(character?.position);
  const walking = $derived(character?.walking);

  const base = $derived(loopBase(loops, pickedLoop));

  // Making a loop from the picked one: its name.
  let newName = $state("");

  function saveMine() {
    if (!session || !base) return;
    onsaveloop?.(session.id, newName, base.id, insertStops(base.stops, staged));
    staged = [];
  }

  /** A loop `run_loop` names: a generated loop by its id, a MegaMud loop by its file. */
  type Runnable = Pick<GeneratedLoop, "id" | "name" | "stops">;
  function mmRunnable(m: MegaMudLoop): Runnable {
    return { id: m.file, name: m.description || m.file, stops: m.stops };
  }

  // Running a loop: the bot's task, while it is not stopped. Its stops' ticks are the brain's;
  // another loop's are kept here until it is run.
  const task = $derived(runningTask(character?.bot));
  let unticked = $state<Record<string, string[]>>({});

  function skipped(l: Runnable): string[] {
    return task?.loop_id === l.id ? task.skip.map(keyOf) : (unticked[l.id] ?? []);
  }

  function skipOf(l: Runnable, keys: string[]): RoomKey[] {
    return l.stops.filter((s) => keys.includes(keyOf(s))).map((s) => ({ map: s.map, room: s.room }));
  }

  /** Tick or untick a stop: for the loop the bot runs, the brain is told at once. */
  function toggleStop(l: Runnable, s: LoopStop) {
    const k = keyOf(s);
    const was = skipped(l);
    const now = was.includes(k) ? was.filter((x) => x !== k) : [...was, k];
    unticked = { ...unticked, [l.id]: now };
    if (session && task?.loop_id === l.id) onrunloop?.(session.id, l.id, skipOf(l, now));
  }

  /** A loop's tooltip: its stops in order. */
  function stopsTip(stops: LoopStop[]): string {
    return stops.map((s, i) => `${i + 1}. ${s.name}${s.arena ? " (arena)" : s.lair ? " (lair)" : ""}`).join("\n");
  }

  function runLoop(l: Runnable) {
    if (session && !locked) onrunloop?.(session.id, l.id, skipOf(l, skipped(l)));
  }
  /** The room the list is measured from. */
  const loopsAround = $derived.by(() => {
    if (!loops) return "";
    const a = loops.anchor;
    return roomName(a) || `${a.map}:${a.room}`;
  });

  // The list is the nearest loops, from the character's room, nearest first: the ones that
  // match what is typed, from anywhere the character can walk to. The brain does the finding.
  let loopQuery = $state("");
  let loopTimer: ReturnType<typeof setTimeout> | undefined;
  let lastAsked = 0;

  /** The loops of the brain's last answer, nearest first (generated, the player's own and MegaMud's together). */
  type Entry = { key: string; kind: "generated" | "custom" | "megamud"; distance: number; g?: GeneratedLoop; m?: MegaMudLoop };
  const entries = $derived.by((): Entry[] => {
    if (!loops || loops.session !== session?.id) return [];
    const far = Number.MAX_SAFE_INTEGER;
    const all: Entry[] = [
      ...loops.generated.map((g): Entry => ({ key: g.id, kind: "generated", distance: g.distance ?? far, g })),
      ...(loops.custom ?? []).map((g): Entry => ({ key: g.id, kind: "custom", distance: g.distance ?? far, g })),
      ...loops.megamud.map((m): Entry => ({ key: `mm:${m.file}`, kind: "megamud", distance: m.distance ?? far, m })),
    ];
    const label = (e: Entry) => (e.g ? e.g.name : (e.m?.description || e.m?.file || "")).toLowerCase();
    const steps = (e: Entry) => (e.g ?? e.m)!.steps;
    const cannot = (e: Entry) => (e.m && !e.m.runnable ? 1 : 0);
    // Nearest first; among equals, what can run, then the shorter, then by the name shown.
    return all.sort(
      (x, y) => x.distance - y.distance || cannot(x) - cannot(y) || steps(x) - steps(y) || label(x).localeCompare(label(y)),
    );
  });

  /** The loops whose stops are listed (collapsed by default: a loop can have dozens). */
  let stopsOpen = $state.raw<Set<string>>(new Set());
  function toggleStops(key: string) {
    const next = new Set(stopsOpen);
    if (!next.delete(key)) next.add(key);
    stopsOpen = next;
  }

  /** The whole description of a row, for its tooltip: name, file, author, how far, the stops. */
  function rowTip(e: Entry): string {
    const head: string[] = [];
    if (e.g) head.push(e.g.name, loopText(e.g));
    if (e.m) head.push(e.m.description || e.m.file, `${e.m.file}${e.m.author ? ` by ${e.m.author}` : ""}`, loopText(e.m));
    if (e.distance !== Number.MAX_SAFE_INTEGER) head.push(`${e.distance} ${e.distance === 1 ? "step" : "steps"} from the character`);
    if (e.m && !e.m.runnable) head.push(`cannot be run: ${e.m.reason}`);
    return `${head.join("\n")}\n\n${stopsTip((e.g ?? e.m)!.stops)}`;
  }

  function askLoops() {
    lastAsked = Date.now();
    if (session) onloops?.(session.id, LOOP_RADIUS, loopQuery.trim() || undefined, LOOPS_SHOWN);
  }

  /** Ask after a pause in the typing. */
  function askLoopsSoon(ms = FIND_DEBOUNCE_MS) {
    clearTimeout(loopTimer);
    loopTimer = setTimeout(askLoops, ms);
  }

  // Opening the list asks again, so it is around where the character is now.
  function toggleLoops() {
    loopsOpen = !loopsOpen;
    if (loopsOpen) askLoops();
  }

  function openLoops() {
    if (!loopsOpen) toggleLoops();
  }

  function onloopinput() {
    loopsOpen = true;
    askLoopsSoon();
  }

  /** Esc clears what is typed, and again closes the list. */
  function onloopkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || (!loopQuery && !loopsOpen)) return;
    e.preventDefault();
    e.stopPropagation();
    if (loopQuery) {
      loopQuery = "";
      askLoopsSoon(0);
    } else {
      loopsOpen = false;
    }
  }

  // The character moves on while the list is open and standing still: the nearest are not the
  // same, so ask again (not more than every few seconds).
  $effect(() => {
    const room = position?.room;
    if (!loopsOpen || room === undefined || walking) return;
    untrack(() => {
      if (Date.now() - lastAsked > LOOPS_REFRESH_MS) askLoopsSoon(1500);
    });
  });

  // Another character: what is typed stays, and the brain is asked again for it.
  let lastSession: string | undefined;
  $effect(() => {
    const id = session?.id;
    if (id === lastSession) return;
    lastSession = id;
    if (!id) return;
    untrack(() => {
      if (loopsOpen) askLoopsSoon(0);
    });
  });

  /** Pick a loop to keep it drawn (again to let it go). */
  function pickLoop(id: string) {
    pickedLoop = pickedLoop === id ? null : id;
    staged = [];
    onpick?.(pickedLoop);
  }
</script>

<!-- A loop's run button, or that it is running; its stops to tick are listed under its row. -->
{#snippet runButton(l: Runnable)}
  {#if task?.loop_id === l.id}
    <span class="running" title="The bot is running this loop">▶ {task.stop + 1}/{task.stops.length}</span>
  {:else}
    <button class="run" disabled={!!locked} onclick={() => runLoop(l)} title={locked ?? "Hunt round this loop: fight at each ticked stop"}
      >run</button
    >
  {/if}
{/snippet}

<!-- A loop's stops, with a tick for each: pass by the ones unticked. -->
{#snippet stopList(l: Runnable)}
  <ul class="stops" aria-label={`Stops of ${l.name}`}>
    {#each l.stops as s, i (keyOf(s))}
      <li class:at={task?.loop_id === l.id && task.stop === i}>
        <label title={stopTip(s)}>
          <input type="checkbox" checked={!skipped(l).includes(keyOf(s))} onchange={() => toggleStop(l, s)} />
          {i + 1}. {s.name}
        </label>
      </li>
    {/each}
  </ul>
{/snippet}

<div class="loops" aria-label="Loops">
  <div class="head field">
    <label title="Find a loop to run, near the character or anywhere you search"
      ><span class="name">Loop</span><input
        type="search"
        placeholder="name, file, author or stop…"
        aria-label="Find a loop"
        bind:value={loopQuery}
        onfocus={openLoops}
        oninput={onloopinput}
        onkeydown={onloopkeydown}
      /></label
    >
    <button class="toggle" aria-label="Loop list" aria-expanded={loopsOpen} onclick={toggleLoops}>{loopsOpen ? "▾" : "▸"}</button>
  </div>
  {#if loopsOpen}
    {#if !loops || loops.session !== session?.id}
      <p class="dim">Asking the brain…</p>
    {:else}
      <div class="dim around">
        {#if loopQuery.trim()}
          {entries.length} nearest of {loops.matches} matching “{loopQuery.trim()}”
        {:else}
          the {entries.length} nearest of {loops.matches} loops
        {/if}
        · nearest first, from {loopsAround}
      </div>
      <ul aria-label="Loops">
        {#each entries as e (e.key)}
          {@const l = e.g}
          {@const m = e.m}
          {@const r = l ?? (m ? mmRunnable(m) : undefined)!}
          {@const running = task?.loop_id === r.id}
          <li class="row" class:on={pickedLoop === e.key} class:isrunning={running}>
            <div class="line">
              <span class="dist" title="Steps from the character to the nearest room of this loop">{e.distance === Number.MAX_SAFE_INTEGER ? "?" : e.distance}</span>
              <button
                class="pick"
                aria-pressed={pickedLoop === e.key}
                title={rowTip(e)}
                onclick={() => pickLoop(e.key)}
                onpointerenter={() => (hoverLoop = e.key)}
                onpointerleave={() => (hoverLoop = null)}
                onfocus={() => (hoverLoop = e.key)}
                onblur={() => (hoverLoop = null)}>{l ? l.name : m!.description || m!.file}</button
              >
              <span class="acts">
                <button
                  class="walk"
                  disabled={!!locked}
                  title={locked ?? undefined}
                  onclick={() => session && !locked && onwalkloop?.(session.id, r.id)}>walk once</button
                >
                {#if m && !m.runnable}
                  <button class="run" disabled title={m.reason}>run</button>
                {:else}
                  {@render runButton(r)}
                {/if}
                {#if e.kind === "custom" && l}
                  <button class="walk" title="Forget this loop" onclick={() => session && ondeleteloop?.(session.id, l.id)}
                    >delete</button
                  >
                {/if}
              </span>
            </div>
            <div class="meta dim" title={rowTip(e)}>
              {#if m}{`${m.file} · `}{/if}{#if e.kind === "custom"}{"mine · "}{/if}{loopText(l ?? m!)}
              {#if m && !m.runnable}<span class="reason">{` · ${m.reason}`}</span>{/if}
              <button class="stopsbtn" aria-expanded={stopsOpen.has(e.key)} onclick={() => toggleStops(e.key)}
                >stops {stopsOpen.has(e.key) ? "▾" : "▸"}</button
              >
            </div>
            {#if stopsOpen.has(e.key)}
              {@render stopList(r)}
            {/if}
          </li>
        {:else}
          <li class="dim">
            {#if loopQuery.trim()}
              No loop matches “{loopQuery.trim()}”.
            {:else}
              No loops in reach.
            {/if}
          </li>
        {/each}
      </ul>
      {#if base}
        <div class="make" aria-label="Make a loop from {base.name}">
          <span class="dim">Make a loop from {base.name}:</span>
          <input bind:value={newName} placeholder="name for your loop" aria-label="Name for your loop" spellcheck="false" />
          {#each staged as s, i (i)}
            <div class="staged">
              + {s.name}
              <label>
                after stop
                <input
                  type="number"
                  min="0"
                  max={base.stops.length}
                  placeholder="end"
                  value={s.after ?? ""}
                  onchange={(e) => {
                    const v = e.currentTarget.value;
                    staged = staged.map((x, j) => (j === i ? { ...x, after: v === "" ? null : Number(v) } : x));
                  }}
                />
              </label>
              <button class="walk" onclick={() => (staged = staged.filter((_, j) => j !== i))}>remove</button>
            </div>
          {/each}
          <button class="run" disabled={newName.trim() === ""} onclick={saveMine}
            >save as my loop{staged.length > 0 ? ` (+${staged.length})` : ""}</button
          >
          <span class="dim">Rooms to add: find them in the go box, or click one on the map, then “add to loop”.</span>
        </div>
      {/if}
    {/if}
  {/if}
</div>

<style>
  .loops {
    padding: 2px 1ch;
    max-height: 38%;
    overflow-y: auto;
    border-bottom: 1px solid var(--line);
  }
  .field {
    display: flex;
    align-items: center;
    gap: 1ch;
    padding: 2px 0;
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
  .head {
    position: sticky;
    top: 0;
    background: var(--surface-inset);
    z-index: 1;
  }
  li.row {
    display: block;
    padding: 1px 0;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 1ch;
    white-space: nowrap;
  }
  .line .pick {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: left;
  }
  .acts {
    flex: none;
    display: flex;
    align-items: center;
    gap: 1ch;
  }
  .meta {
    padding-left: 4ch;
    font-size: 0.85em;
    line-height: 1.2;
  }
  .meta .reason {
    color: var(--state-danger);
  }
  .stopsbtn {
    background: none;
    color: var(--text);
    padding: 0 0 0 1ch;
  }
  li.isrunning .running {
    color: var(--state-running);
  }
  li.isrunning {
    border-left: 2px solid var(--state-running);
  }
  .around {
    padding: 2px 0;
  }
  .dist {
    min-width: 3ch;
    text-align: right;
    color: var(--state-good);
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
  p {
    margin: 0;
  }
  .pick {
    color: var(--emphasis);
    background: none;
    padding: 0;
  }
  li.on .pick {
    color: var(--text-on-fill);
    background: var(--emphasis);
    padding: 0 1ch;
  }
  .walk {
    background: var(--state-good);
    color: var(--text-on-fill);
  }
  .run {
    background: var(--state-good);
    color: var(--text-on-fill);
  }
  .run:disabled {
    background: var(--state-off);
    cursor: default;
  }
  .running {
    color: var(--state-running);
  }
  ul.stops {
    padding-left: 4ch;
    max-height: 12em;
    overflow-y: auto;
  }
  .make {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5ch 1ch;
    padding: 2px 0;
  }
  .make .staged {
    flex-basis: 100%;
  }
  ul.stops li.at {
    color: var(--text-strong);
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
