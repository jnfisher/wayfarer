<script lang="ts">
  import { untrack } from "svelte";
  import {
    carryPan,
    DEFAULT_ZOOM,
    describeRoom,
    drawMap,
    drawnLoop as loopToDraw,
    keyOf,
    loopBase,
    roomAt,
    runningTask,
    zoomAt,
    ZOOMS,
    type Loops,
    type MapView,
    type StagedStop,
    type ViewState,
  } from "./lib/map";
  import { centreOn, loadGoFight, saveGoFight, type FoundMessage, type GoRow } from "./lib/goto";
  import type { LayoutStorage } from "./lib/layout";
  import { FONT_FAMILY, mapColours, onThemeChange } from "./lib/theme";
  import { lockedTitle } from "./lib/parties";
  import GoBox from "./map/GoBox.svelte";
  import LoopsList from "./map/LoopsList.svelte";
  import WalkBar from "./map/WalkBar.svelte";
  import type { CharacterState, FoundRoom, MapRoom, RoomKey, SessionInfo } from "./proto";

  interface Props {
    /** The focused tile's session, which the panel follows. */
    session: SessionInfo | undefined;
    /** The brain's last `map_view` for it. */
    view: MapView | undefined;
    character: CharacterState | undefined;
    attached: boolean | null;
    /** Walk there; `stopShort` false walks into a boss lair, `fight` false fights nothing on
     * the way (left out: the brain's defaults). */
    onwalk: (session: string, map: number, room: number, stopShort?: boolean, fight?: boolean) => void;
    /** "fight on the way" changed: for the Go tos under way, every character's. */
    onfightchange?: (fight: boolean) => void;
    onstop: (session: string) => void;
    /** The brain's last `loops` for it. */
    loops?: Loops;
    /** Ask for the nearest loops, at most `limit`, those matching `query` if given (`radius`:
     * how far the generated ones are made around the character). */
    onloops?: (session: string, radius?: number, query?: string, limit?: number) => void;
    /** Walk a loop once (a generated loop's id, or a MegaMud loop's file). */
    onwalkloop?: (session: string, id: string) => void;
    /** Run a loop (by id or file), passing by the stops in `skip` (the unticked ones). */
    onrunloop?: (session: string, id: string, skip: RoomKey[]) => void;
    /** Keep a loop of the player's own: a name, the stops in order, the loop it was made from. */
    onsaveloop?: (session: string, name: string, base: string | undefined, stops: RoomKey[]) => void;
    /** Delete a loop of the player's own (`custom:...`). */
    ondeleteloop?: (session: string, id: string) => void;
    /** The brain's last `found` for it. */
    found?: FoundMessage;
    /** Find rooms, places and monsters by part of a name. */
    onfind?: (session: string, query: string) => void;
    /** Ask for a view around `room`, to look at a place far away, or around the character again. */
    onlook?: (session: string, room?: RoomKey) => void;
    /** Bumped by Alt+G: open the go box and focus it. */
    goAsked?: number;
    /** The leader's name when the character follows one: its own walks are off. */
    following?: string | null;
    /** A line over the map, for the new panel showing this one with an old world pack. */
    note?: string;
    /** Show the "fight on the way" tick. The new panel's fallback for an old pack leaves it out:
     * its walks do not take it, and the tick would change this page's stored setting. */
    fightTick?: boolean;
  }

  let {
    session,
    view,
    character,
    attached,
    onwalk,
    onfightchange = () => {},
    onstop,
    following = null,
    loops,
    onloops,
    onwalkloop,
    onrunloop,
    onsaveloop,
    ondeleteloop,
    found,
    onfind,
    onlook,
    goAsked = 0,
    note,
    fightTick = true,
  }: Props = $props();

  function storage(): LayoutStorage | undefined {
    try {
      return window.localStorage;
    } catch {
      return undefined;
    }
  }
  /** "fight on the way", for every Go to (a click on the map, the go box), every character's,
   * and the ones under way when it changes (kept in the browser). */
  let goFight = $state(loadGoFight(storage()));
  /** `walk_to`'s `fight`: left out while ticked. */
  const fightArg = $derived(goFight || !fightTick ? undefined : false);

  function toggleFight() {
    goFight = !goFight;
    saveGoFight(storage(), goFight);
    onfightchange(goFight);
  }

  /** A row of the go box chosen: centre the map on its room when it is in view. */
  function choose(room: FoundRoom | undefined) {
    const c = centreOn(view, zoom, room);
    if (c) {
      ({ panX, panY, level } = c);
      moved = true;
    }
  }

  /** Why the character's own walks are off: it follows a leader. */
  const locked = $derived(following ? lockedTitle(following) : null);

  /** Show the map around a room, route or no route, however far: the brain lays it out. */
  function look(room: RoomKey | undefined) {
    if (room && session) onlook?.(session.id, room);
  }

  let canvas = $state<HTMLCanvasElement>();
  let width = $state(0);
  let height = $state(0);
  let zoom = $state(DEFAULT_ZOOM);
  let panX = $state(0);
  let panY = $state(0);
  let level = $state(0);
  /** The user has panned or changed level: new views keep the place instead of recentring. */
  let moved = $state(false);
  let hover = $state<MapRoom | null>(null);
  let tip = $state<{ x: number; y: number; lines: string[] } | null>(null);

  const position = $derived(character?.position);
  const known = $derived(position?.room !== undefined);
  /** The believed room: the view's centre, unless the view looks at another room. */
  const here = $derived<RoomKey | undefined>(
    position?.map != null && position.room != null ? { map: position.map, room: position.room } : view?.center,
  );
  /** The view is laid out around a room the character is not in (the eye in the go box). */
  const looking = $derived(!!view && !!here && keyOf(view.center) !== keyOf(here));
  // The loops list's loop hovered and the one picked (a generated loop's id, or `mm:` and a
  // MegaMud file), and the rooms staged for a loop made from the picked one.
  let hoverLoop = $state<string | null>(null);
  let pickedLoop = $state<string | null>(null);
  let staged = $state<StagedStop[]>([]);
  const base = $derived(loopBase(loops, pickedLoop));

  function stage(row: GoRow) {
    const r = row.room;
    if (!r) return;
    staged = [...staged, { map: r.map, room: r.room, name: row.text, after: null }];
  }
  const task = $derived(runningTask(character?.bot));
  // A loop hovered or picked in the list; else the one the bot runs, its stop marked (C-092).
  const drawnLoop = $derived(loopToDraw(loops, hoverLoop, pickedLoop, task));
  /** A room's name, from the map or the loops listed. */
  function roomName(k: RoomKey): string | undefined {
    const r = view?.rooms.find((x) => keyOf(x) === keyOf(k));
    if (r?.name) return r.name;
    const all = [...(loops?.generated ?? []), ...(loops?.custom ?? []), ...(loops?.megamud ?? [])];
    for (const l of all) {
      const s = l.stops.find((x) => keyOf(x) === keyOf(k));
      if (s) return s.name;
    }
    return undefined;
  }

  /** A loop picked: show the floor of its first stop. */
  function pickLoop() {
    const first = loopToDraw(loops, null, pickedLoop, undefined)?.path[0];
    const r = first && view?.rooms.find((x) => keyOf(x) === keyOf(first) && !x.collides);
    if (r && r.level !== level) {
      level = r.level;
      moved = true;
    }
  }
  const vs = $derived<ViewState>({ width, height, zoom, panX, panY, level, here, hover, loop: drawnLoop });
  const levels = $derived(view ? [...new Set(view.rooms.map((r) => r.level))].sort((a, b) => a - b) : []);

  function recentre() {
    moved = false;
    panX = 0;
    panY = 0;
    level = view?.level ?? 0;
  }

  /** The `centre` button: back to the character, from a pan or from a look at another room. */
  function centre() {
    if (looking && session) onlook?.(session.id);
    recentre();
  }

  // A new view: recentre on the believed room, or keep a moved view where it was. A view
  // around another room (a look) starts centred on it, whatever was moved before.
  let last: MapView | undefined;
  $effect(() => {
    const next = view;
    if (next === last) return;
    const prev = last;
    last = next;
    if (!next) return;
    untrack(() => {
      if (moved && !looking && prev && prev.session === next.session) {
        ({ panX, panY } = carryPan(prev, next, vs));
      } else {
        recentre();
      }
      hover = null;
      tip = null;
    });
  });

  // The map draws in the theme's colours: a switch draws it again.
  let themeTick = $state(0);
  $effect(() => onThemeChange(() => themeTick++));

  // Draw at the device's pixel ratio so the VGA look stays sharp on Retina.
  $effect(() => {
    if (!canvas || !view || width === 0 || height === 0) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    void themeTick;
    drawMap(ctx, view, vs, FONT_FAMILY, mapColours());
  });

  // Pointer: a press that does not move is a click (walk there); one that moves pans.
  let press: { x: number; y: number; panX: number; panY: number; dragged: boolean } | null = null;

  function local(e: PointerEvent | WheelEvent): [number, number] {
    const r = canvas!.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  }

  function onpointerdown(e: PointerEvent) {
    if (e.button !== 0) return;
    canvas?.setPointerCapture(e.pointerId);
    press = { x: e.clientX, y: e.clientY, panX, panY, dragged: false };
  }

  function onpointermove(e: PointerEvent) {
    if (press) {
      const [dx, dy] = [e.clientX - press.x, e.clientY - press.y];
      if (press.dragged || Math.hypot(dx, dy) > 4) {
        press.dragged = true;
        moved = true;
        panX = press.panX + dx;
        panY = press.panY + dy;
        tip = null;
        return;
      }
    }
    if (!view) return;
    const [x, y] = local(e);
    const room = roomAt(view, vs, x, y);
    hover = room;
    tip = room ? { x, y, lines: describeRoom(view, room, here) } : null;
  }

  function onpointerup(e: PointerEvent) {
    const p = press;
    press = null;
    if (!p || p.dragged || !view || !session || locked) return;
    const [x, y] = local(e);
    const room = roomAt(view, vs, x, y);
    if (room && !(here && keyOf(room) === keyOf(here))) {
      onwalk(session.id, room.map, room.room, undefined, fightArg);
    }
  }

  function onpointerleave() {
    if (!press) {
      hover = null;
      tip = null;
    }
  }

  function onwheel(e: WheelEvent) {
    e.preventDefault();
    if (e.deltaY === 0) return;
    const [x, y] = local(e);
    const next = zoomAt(vs, e.deltaY < 0 ? 1 : -1, x, y);
    if (next.zoom === zoom) return;
    moved = moved || next.panX !== 0 || next.panY !== 0;
    ({ zoom, panX, panY } = next);
    tip = null;
  }

  // Svelte adds wheel handlers as passive, which can't stop the page scrolling.
  $effect(() => {
    const c = canvas;
    if (!c) return;
    c.addEventListener("wheel", onwheel, { passive: false });
    return () => c.removeEventListener("wheel", onwheel);
  });

  function changeLevel(step: number) {
    const i = levels.indexOf(level) + step;
    if (i < 0 || i >= levels.length) return;
    level = levels[i];
    moved = level !== view?.level || panX !== 0 || panY !== 0;
  }
</script>

<div class="map">
  {#if !attached}
    <p class="msg">No brain attached: the map needs one (<code>wayfarer brain</code>).</p>
  {:else if !session}
    <p class="msg">No character.</p>
  {:else if !known}
    <p class="msg">position unknown: re-sync or look</p>
  {:else}
    {#if note}
      <p class="msg locked">{note}</p>
    {/if}
    {#if locked}
      <p class="msg locked">{locked}</p>
    {/if}
    <GoBox
      {session}
      {character}
      {found}
      {onfind}
      onwalk={(id, map, room, stopShort) => onwalk(id, map, room, stopShort, fightArg)}
      onlook={look}
      onchoose={choose}
      {goAsked}
      {locked}
      {base}
      onstage={stage}
    >
      {#snippet extra()}
        {#if fightTick}
          <label
            class="fight"
            title="Whether a Go to (a click on the map or the go box) fights on the way. Unticked, it fights nothing until it arrives, not even what attacks; it runs below the flee line. Changing it changes the walks under way too."
          >
            <input type="checkbox" checked={goFight} onchange={toggleFight} /> fight on the way
          </label>
        {/if}
      {/snippet}
    </GoBox>
    <LoopsList
      {session}
      {character}
      {loops}
      {onloops}
      {onwalkloop}
      {onrunloop}
      {onsaveloop}
      {ondeleteloop}
      {locked}
      {roomName}
      bind:hoverLoop
      bind:pickedLoop
      bind:staged
      onpick={pickLoop}
    />
    <div class="canvas" bind:clientWidth={width} bind:clientHeight={height}>
      <div class="tools">
        <span class="dim">level</span>
        <button aria-label="Level down" disabled={levels.indexOf(level) <= 0} onclick={() => changeLevel(-1)}>▼</button>
        <span class="level">{level}</span>
        <button aria-label="Level up" disabled={levels.indexOf(level) >= levels.length - 1} onclick={() => changeLevel(1)}>▲</button>
        <span class="dim">zoom {zoom + 1}/{ZOOMS.length}</span>
        {#if moved || looking}
          <button onclick={centre} title={looking ? "Back to the map around the character" : undefined}>centre</button>
        {/if}
        {#if (position?.candidates ?? 0) > 1}
          <span class="maybe">{position?.candidates} candidates</span>
        {/if}
      </div>
      <div class="here" class:lost={position?.map == null} role="status" aria-label="Location" title="Where the brain believes the character is: map:room">
        {position?.map != null && position.room != null ? `${position.map}:${position.room}` : "unknown"}{(position?.candidates ?? 0) > 1
          ? ` (1 of ${position?.candidates})`
          : ""}
      </div>
      {#if view}
        <canvas
          bind:this={canvas}
          style:width="{width}px"
          style:height="{height}px"
          aria-label="Map around {position?.title ?? 'the character'}"
          {onpointerdown}
          {onpointermove}
          {onpointerup}
          {onpointerleave}
        ></canvas>
        {#if tip}
          <div class="tip" style:left="{tip.x + 12}px" style:top="{tip.y + 12}px">
            {#each tip.lines as l, i}
              <div class:name={i === 0}>{l}</div>
            {/each}
          </div>
        {/if}
      {:else}
        <p class="msg">Waiting for the map from the brain…</p>
      {/if}
    </div>
    <WalkBar {session} {character} {roomName} {onstop}>
      {#snippet idle()}
        <span class="dim">Click a room to walk there.</span>
      {/snippet}
    </WalkBar>
  {/if}
</div>

<style>
  .map {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .msg {
    margin: 1em 1ch;
    color: var(--text-dim);
  }
  .msg.locked {
    margin: 2px 1ch;
    color: var(--accent);
  }
  .fight {
    color: var(--text-dim);
    white-space: nowrap;
  }
  label {
    display: flex;
    align-items: center;
    gap: 0.5ch;
  }
  .canvas {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .tools {
    position: absolute;
    top: 2px;
    left: 1ch;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 1ch;
    padding: 0 1ch;
    background: var(--surface-inset);
  }
  .here {
    position: absolute;
    top: 2px;
    right: 1ch;
    z-index: 1;
    padding: 0 1ch;
    background: var(--surface-inset);
    color: var(--accent);
    pointer-events: none;
  }
  .here.lost {
    color: var(--state-danger);
  }
  canvas {
    position: absolute;
    inset: 0;
    display: block;
    cursor: pointer;
    touch-action: none;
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
  .level {
    color: var(--text-strong);
  }
  .maybe {
    color: var(--emphasis);
  }
  .tip {
    position: absolute;
    pointer-events: none;
    padding: 0 1ch;
    max-width: 40ch;
    color: var(--text);
    background: var(--surface-overlay);
    border: 1px solid var(--accent);
    white-space: nowrap;
    z-index: 1;
  }
  .tip .name {
    color: var(--text-strong);
  }
  .tip div {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dim {
    color: var(--text-dim);
  }
  code {
    color: var(--text);
  }
</style>
