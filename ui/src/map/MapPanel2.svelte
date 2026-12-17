<script lang="ts">
  // The new page's map panel (C-171, docs/web-ui.md "The map"): one character's sheet drawn on
  // fixed places, zoomed smoothly from a few rooms to the whole sheet, a card for a room and for
  // a marked exit, and the go box, the loops and the walk bar of today's panel (shared with it).
  // A sheet is fetched once and kept; a move of the character changes only its marks.
  import { untrack } from "svelte";
  import MapPanel from "../MapPanel.svelte";
  import GoBox from "./GoBox.svelte";
  import LoopsList from "./LoopsList.svelte";
  import WalkBar from "./WalkBar.svelte";
  import MapCanvas from "./MapCanvas.svelte";
  import RoomCard from "./RoomCard.svelte";
  import ExitCard from "./ExitCard.svelte";
  import { drawnLoop as loopToDraw, keyOf, loopBase, runningTask, type Loops, type MapView, type StagedStop } from "../lib/map";
  import type { FoundMessage, GoRow } from "../lib/goto";
  import { lockedTitle } from "../lib/parties";
  import { roomCardKey } from "../lib/command";
  import { capital, exitCardKey, markWords, positionText, roomTip, wayWord } from "../lib/map-cards";
  import type { MapMode } from "../lib/map-panel";
  import {
    barredSet,
    centreOn,
    DIRS,
    farScale,
    indexOf,
    MARK_NONE,
    nearestStep,
    ROOM_BOSS,
    sheetMarks,
    stepFrom,
    stepLevel,
    STEPS,
    visitedMask,
    zoomTo,
    type ExitMark,
    type SheetIndex,
    type SheetView,
  } from "../lib/sheet";
  import type { SheetLoop } from "../lib/sheet-draw";
  import type { CharacterState, MapExitCard, MapRoomCard, RoomKey, SessionInfo } from "../proto";

  interface Props {
    session: SessionInfo | undefined;
    character: CharacterState | undefined;
    attached: boolean | null;
    mode: MapMode;
    onmode: (mode: MapMode) => void;
    onclose: () => void;
    /** Pressed on the header: the popped-over panel is moved by it. */
    onheaderdown?: (e: PointerEvent) => void;
    /** The sheets the page keeps, by id. */
    sheets: Record<number, SheetIndex>;
    /** Why the brain has no sheet for this character (`no places`, …), when it said so. */
    missing?: string;
    /** Ask for a sheet: by id, or the character's. */
    onsheet: (session: string, sheet?: number) => void;
    roomCards: Record<string, MapRoomCard>;
    onroomcard: (session: string, map: number, room: number) => void;
    exitCards: Record<string, MapExitCard>;
    onexitcard: (session: string, map: number, room: number, dir: string) => void;
    /** Walk there; `stopShort` false walks into a boss lair (left out: the brain's default). */
    onwalk: (session: string, map: number, room: number, stopShort?: boolean) => void;
    onstop: (session: string) => void;
    loops?: Loops;
    onloops?: (session: string, radius?: number, query?: string, limit?: number) => void;
    onwalkloop?: (session: string, id: string) => void;
    onrunloop?: (session: string, id: string, skip: RoomKey[]) => void;
    onsaveloop?: (session: string, name: string, base: string | undefined, stops: RoomKey[]) => void;
    ondeleteloop?: (session: string, id: string) => void;
    found?: FoundMessage;
    onfind?: (session: string, query: string) => void;
    goAsked?: number;
    following?: string | null;
    /** For a world pack built before places: today's drawing, its view and look. */
    view?: MapView;
    onlook?: (session: string, room?: RoomKey) => void;
  }

  let {
    session,
    character,
    attached,
    mode,
    onmode,
    onclose,
    onheaderdown,
    sheets,
    missing,
    onsheet,
    roomCards,
    onroomcard,
    exitCards,
    onexitcard,
    onwalk,
    onstop,
    loops,
    onloops,
    onwalkloop,
    onrunloop,
    onsaveloop,
    ondeleteloop,
    found,
    onfind,
    goAsked = 0,
    following: leader = null,
    view: oldView,
    onlook,
  }: Props = $props();

  const who = $derived(session?.name ?? "the character");
  const marks = $derived(character?.map);
  const position = $derived(character?.position);
  const known = $derived(position?.room !== undefined);
  const locked = $derived(leader ? lockedTitle(leader) : null);

  // The sheet shown: the character's, or another one an exit or the go box led to.
  let shownSheet = $state<number | null>(null);
  const sheetId = $derived(shownSheet ?? marks?.sheet);
  const sheet = $derived(sheetId !== undefined ? sheets[sheetId] : undefined);
  const away = $derived(shownSheet !== null && shownSheet !== marks?.sheet);
  // Another character: back on its own sheet, following it.
  let lastSession: string | undefined;
  $effect(() => {
    const id = session?.id;
    if (id === lastSession) return;
    lastSession = id;
    untrack(() => {
      shownSheet = null;
      following = true;
      opened = null;
      pending = null;
    });
  });

  // Ask for the sheet shown when the page lacks it (the page dedupes the asks). With no sheet in
  // the marks, ask for the character's anyway: the answer says why there is none.
  $effect(() => {
    if (!session || !attached || !known) return;
    if (sheetId !== undefined) {
      if (!sheets[sheetId]) onsheet(session.id, sheetId);
    } else if (!missing) {
      onsheet(session.id);
    }
  });

  // The view: following the character until the player moves it.
  let following = $state(true);
  let view = $state<SheetView>({ scale: STEPS[1].scale, ox: 0, oy: 0, level: 0 });
  let width = $state(0);
  let height = $state(0);
  let drawMs = $state(0);
  let drawn = $state(0);

  const visited = $derived(sheet && !away ? visitedMask(sheet, marks?.visited) : undefined);
  const onSheet = $derived(sheet ? sheetMarks(sheet, away ? undefined : marks, visited) : undefined);
  // The same set while its contents are, so a move (new marks) does not plan the view again.
  let lastBarred = new Set<string>();
  const barred = $derived.by(() => {
    const next = barredSet(away ? undefined : marks);
    if (next.size === lastBarred.size && [...next].every((k) => lastBarred.has(k))) return lastBarred;
    lastBarred = next;
    return next;
  });
  const here = $derived(onSheet?.here ?? -1);

  // Follow: the character's room in the middle, on its level, as it moves and as the panel's
  // size changes. Nothing is fetched or laid out: the view moves.
  $effect(() => {
    if (!following || !sheet || here < 0 || width === 0 || height === 0) return;
    const [x, y, level] = [sheet.x[here], sheet.y[here], sheet.level[here]];
    untrack(() => {
      view = centreOn({ ...view, level }, x, y, width, height);
    });
  });

  /** Centre goes back to the character and follows it. */
  function centre() {
    shownSheet = null;
    following = true;
    opened = null;
  }

  // Zoom by the buttons: about the middle, eased over a few frames so nothing jumps; Far also
  // glides to the sheet's middle.
  let anim = 0;
  function zoomSmooth(target: number, to?: [number, number]) {
    cancelAnimationFrame(anim);
    const from = view.scale;
    const [fx, fy] = [view.ox + width / 2 / view.scale, view.oy + height / 2 / view.scale];
    const start = performance.now();
    const step = (t: number) => {
      const k = Math.min(1, (t - start) / 180);
      const e = 1 - Math.pow(1 - k, 3);
      const sc = Math.exp(Math.log(from) + (Math.log(target) - Math.log(from)) * e);
      view = to
        ? centreOn({ ...view, scale: sc }, fx + (to[0] - fx) * e, fy + (to[1] - fy) * e, width, height)
        : zoomTo(view, sc, width / 2, height / 2);
      if (k < 1) anim = requestAnimationFrame(step);
    };
    anim = requestAnimationFrame(step);
  }
  $effect(() => () => cancelAnimationFrame(anim));
  function zoomStep(dir: 1 | -1) {
    zoomSmooth(stepFrom(view.scale, dir));
  }
  /** The named step last asked for and its scale: Far's depends on the sheet, so the button
   * lit is the one pressed while the zoom is still where it took it. */
  let named = $state<{ name: string; scale: number } | null>(null);
  function zoomNamed(name: string) {
    if (name === "Far" && sheet) {
      following = false;
      const scale = farScale(sheet, width, height);
      named = { name, scale };
      zoomSmooth(scale, [(sheet.minX + sheet.maxX) / 2, (sheet.minY + sheet.maxY) / 2]);
    } else {
      const scale = STEPS.find((s) => s.name === name)!.scale;
      named = { name, scale };
      zoomSmooth(scale);
    }
  }
  const step = $derived(named && Math.abs(named.scale - view.scale) < 1e-6 ? named.name : nearestStep(view.scale));

  function changeLevel(by: number) {
    if (!sheet) return;
    const level = stepLevel(sheet, view.level, by);
    if (level === view.level) return;
    view = { ...view, level };
    following = false;
    opened = null;
  }
  const levelDown = $derived(!!sheet && stepLevel(sheet, view.level, -1) !== view.level);
  const levelUp = $derived(!!sheet && stepLevel(sheet, view.level, 1) !== view.level);
  const hereLevel = $derived(sheet && here >= 0 ? sheet.level[here] : undefined);

  // The loops list's picks, and the loop drawn: hovered or picked, else the one the bot runs.
  let hoverLoop = $state<string | null>(null);
  let pickedLoop = $state<string | null>(null);
  let staged = $state<StagedStop[]>([]);
  const base = $derived(loopBase(loops, pickedLoop));
  const task = $derived(runningTask(character?.bot));
  const loopShape = $derived(loopToDraw(loops, hoverLoop, pickedLoop, task));
  const loop = $derived.by((): SheetLoop | null => {
    if (!loopShape || !sheet) return null;
    const stops = loopShape.stops.map((k) => indexOf(sheet, k));
    const skip = new Set<number>();
    const skipped = new Set((loopShape.skip ?? []).map(keyOf));
    loopShape.stops.forEach((k, n) => {
      if (skipped.has(keyOf(k))) skip.add(n);
    });
    return { path: loopShape.path.map((k) => indexOf(sheet, k)), stops, at: loopShape.at, skip };
  });

  /** A loop picked: show the level of its first room. */
  function pickLoop() {
    const first = loopToDraw(loops, null, pickedLoop, undefined)?.path[0];
    const i = sheet ? indexOf(sheet, first) : -1;
    if (sheet && i >= 0 && sheet.level[i] !== view.level) {
      view = { ...view, level: sheet.level[i] };
      following = false;
    }
  }

  /** A room's name: from its card, or the loops listed. */
  function roomName(k: RoomKey): string | undefined {
    if (session) {
      const c = roomCards[roomCardKey(session.id, k.map, k.room)];
      if (c) return c.name;
    }
    const all = [...(loops?.generated ?? []), ...(loops?.custom ?? []), ...(loops?.megamud ?? [])];
    for (const l of all) {
      const s = l.stops.find((x) => keyOf(x) === keyOf(k));
      if (s) return s.name;
    }
    return undefined;
  }

  // The card open: a room's, or an exit's. Each open asks the brain afresh (the distance
  // changes as the character moves); what the page had shows meanwhile.
  // A card belongs to the sheet it was opened on (its index and mark are that sheet's): when the
  // sheet shown changes, by the player or by following the character onto another, it closes.
  type Card =
    | { kind: "room"; sheet: number; key: RoomKey; index: number; x: number; y: number }
    | { kind: "exit"; sheet: number; from: RoomKey; dir: string; mark: ExitMark | null; x: number; y: number };
  let opened = $state<Card | null>(null);
  const card = $derived(opened && opened.sheet === sheetId ? opened : null);
  $effect(() => {
    if (opened && opened.sheet !== sheetId) untrack(() => (opened = null));
  });

  function openRoom(i: number, x: number, y: number) {
    if (!sheet || !session) return;
    const key = { map: sheet.map[i], room: sheet.room[i] };
    opened = { kind: "room", sheet: sheet.id, key, index: i, x, y };
    onroomcard(session.id, key.map, key.room);
  }

  function openExit(from: RoomKey, dir: string, mark: ExitMark | null, x: number, y: number) {
    if (!session || sheetId === undefined) return;
    opened = { kind: "exit", sheet: sheetId, from, dir, mark, x, y };
    onexitcard(session.id, from.map, from.room, dir);
  }

  function onmark(m: ExitMark, x: number, y: number) {
    if (!sheet) return;
    // A plain exit to another sheet: show that sheet. A special one has its card first.
    if (m.misfit && m.mark === MARK_NONE && !m.barred && m.toSheet !== 0 && m.toSheet !== sheet.id) {
      showSheet(m.toSheet, m.to);
      return;
    }
    openExit({ map: sheet.map[m.from], room: sheet.room[m.from] }, DIRS[m.dir], m, x, y);
  }

  // Another sheet, or another room of this one, to be centred on once its sheet is here.
  let pending = $state<{ key: RoomKey; open: boolean } | null>(null);
  /** The sheet the player came from, to go back to. */
  function showSheet(id: number, key: RoomKey) {
    shownSheet = id === marks?.sheet ? null : id;
    following = false;
    opened = null;
    pending = { key, open: false };
  }

  function centreRoom(i: number, open: boolean) {
    if (!sheet) return;
    view = centreOn({ ...view, level: sheet.level[i] }, sheet.x[i], sheet.y[i], width, height);
    following = false;
    if (open) openRoom(i, width / 2, height / 2);
    else opened = null;
  }

  // A room to centre on: once its sheet is here and the canvas has a size.
  $effect(() => {
    const p = pending;
    if (!p || !sheet || width === 0) return;
    const i = indexOf(sheet, p.key);
    untrack(() => {
      pending = null;
      if (i >= 0) centreRoom(i, p.open);
    });
  });

  // The go box's eye (and a no-route row's): the room shown, however far. On this sheet it is
  // centred at once; elsewhere its card says where it is, and the panel goes there.
  let looking = $state<RoomKey | null>(null);
  function look(k: RoomKey) {
    if (!session) return;
    const i = sheet ? indexOf(sheet, k) : -1;
    if (i >= 0) {
      centreRoom(i, true);
      return;
    }
    looking = k;
    onroomcard(session.id, k.map, k.room);
  }
  $effect(() => {
    const k = looking;
    if (!k || !session) return;
    const c = roomCards[roomCardKey(session.id, k.map, k.room)];
    if (!c) return;
    untrack(() => {
      looking = null;
      if (c.place) {
        showSheet(c.place[0], k);
        pending = { key: k, open: true };
      }
    });
  });

  function choose(room: RoomKey | undefined) {
    const i = room && sheet ? indexOf(sheet, room) : -1;
    if (i >= 0) {
      view = centreOn({ ...view, level: sheet!.level[i] }, sheet!.x[i], sheet!.y[i], width, height);
      following = false;
    }
  }

  function stageRoom(k: RoomKey, name: string) {
    staged = [...staged, { map: k.map, room: k.room, name, after: null }];
  }
  function stageRow(row: GoRow) {
    if (row.room) stageRoom(row.room, row.text);
  }

  function walk(k: RoomKey, stopShort?: boolean) {
    if (session && !locked) onwalk(session.id, k.map, k.room, stopShort);
  }

  function ondouble(i: number) {
    if (!sheet || i === here) return;
    walk({ map: sheet.map[i], room: sheet.room[i] });
  }

  const roomCard = $derived(
    card?.kind === "room" && session ? roomCards[roomCardKey(session.id, card.key.map, card.key.room)] : undefined,
  );
  const exitCard = $derived(
    card?.kind === "exit" && session ? exitCards[exitCardKey(session.id, card.from.map, card.from.room, card.dir)] : undefined,
  );
  /** Where an exit leads: its card's, else its mark's. */
  const exitTo = $derived.by((): { key: RoomKey; sheet: number } | null => {
    if (card?.kind !== "exit") return null;
    if (card.mark) return { key: card.mark.to, sheet: card.mark.toSheet };
    if (exitCard) {
      const i = sheet ? indexOf(sheet, exitCard.to) : -1;
      return { key: exitCard.to, sheet: i >= 0 ? sheet!.id : 0 };
    }
    return null;
  });
  const showLabel = $derived.by(() => {
    if (!exitTo || !sheet) return null;
    if (exitTo.sheet === sheet.id) return "Show where it leads";
    if (exitTo.sheet === 0) return null;
    return `Show ${sheets[exitTo.sheet]?.name || `sheet ${exitTo.sheet}`}`;
  });
  function exitShow() {
    if (!exitTo || !sheet) return;
    if (exitTo.sheet === sheet.id) {
      const i = indexOf(sheet, exitTo.key);
      if (i >= 0) centreRoom(i, true);
    } else if (exitTo.sheet !== 0) {
      showSheet(exitTo.sheet, exitTo.key);
    }
  }
  /** An exit card's dir chosen from a room card's chips. */
  function chip(dir: string) {
    if (card?.kind !== "room") return;
    openExit(card.key, dir, null, card.x, card.y);
  }

  // The tip under the pointer: a room's map:room, a boss lair's bosses too (asked for on the
  // first hover), a marked exit's kind and where it leads. No names of rooms: those are on the
  // card.
  let pointed = $state<{ room: number; mark: ExitMark | null; x: number; y: number } | null>(null);
  function onhover(room: number, mark: ExitMark | null, x: number, y: number) {
    pointed = room >= 0 || mark ? { room, mark, x, y } : null;
    if (sheet && session && !mark && room >= 0 && sheet.flags[room] & ROOM_BOSS) {
      if (!roomCards[roomCardKey(session.id, sheet.map[room], sheet.room[room])]) onroomcard(session.id, sheet.map[room], sheet.room[room]);
    }
  }
  const tip = $derived.by((): { x: number; y: number; text: string } | null => {
    if (!pointed || !sheet || !session) return null;
    const { room: i, mark: m, x, y } = pointed;
    if (m) {
      const kind = capital(markWords(m.mark));
      const where =
        m.misfit && m.toSheet !== sheet.id
          ? `to ${m.toSheet ? sheets[m.toSheet]?.name || `sheet ${m.toSheet}` : "a room with no place"} (${m.to.map}:${m.to.room})`
          : wayWord(DIRS[m.dir]);
      return { x, y, text: `${kind}, ${where}${m.barred ? `: ${who} cannot pass` : ""}` };
    }
    if (i < 0 || i >= sheet.n) return null;
    const lair = !!(sheet.flags[i] & ROOM_BOSS);
    const c = lair ? roomCards[roomCardKey(session.id, sheet.map[i], sheet.room[i])] : undefined;
    return { x, y, text: roomTip(sheet.map[i], sheet.room[i], lair, c?.bosses?.map((b) => b.name) ?? c?.lair?.bosses) };
  });

  let panelEl = $state<HTMLElement>();
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    if (card) opened = null;
    else onclose();
  }

  /** A card's place: beside the click, kept inside the canvas; above it in the lower half. */
  function cardStyle(c: Card): string {
    const left = Math.max(4, Math.min(c.x + 14, width - 304));
    return c.y > height / 2 ? `left:${left}px;bottom:${Math.max(4, height - c.y + 14)}px` : `left:${left}px;top:${c.y + 14}px`;
  }

  /** The old pack's message: the map is today's drawing until the pack is rebuilt. */
  const OLD_PACK = "This world pack was built before rooms had fixed places: the map is today's drawing. Rebuild the pack (wayfarer import-world) for the new map.";
  const missingText = $derived(
    missing === "the position is unknown"
      ? "position unknown: re-sync or look"
      : missing === "no world pack"
        ? "No world pack: the brain has no map."
        : missing
          ? `No map: ${missing}.`
          : "",
  );
</script>


<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex -->
<section class="panel" aria-label="Map" tabindex="-1" bind:this={panelEl} {onkeydown}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <header class:movable={mode === "over"} onpointerdown={(e) => onheaderdown?.(e)}>
    <span class="dot" class:on={known}></span>
    <span class="title">Map · {who}</span>
    {#if sheet}
      <span class="where">{sheet.name}, level {view.level}</span>
    {/if}
    {#if known && missing !== "no places"}
      <!-- Today's drawing, for an old pack, says it in its own corner. -->
      <span class="room" class:unsure={(position?.candidates ?? 0) > 1} role="status" aria-label="Believed room" title="Where the brain believes {who} is: map:room"
        >{positionText(position)}</span
      >
    {/if}
    <span class="grow"></span>
    {#if away}
      <button onclick={centre} title="Back to the sheet {who} is on, following">Back to {who}</button>
    {/if}
    <button
      onclick={() => onmode(mode === "over" ? "pinned" : "over")}
      title={mode === "over" ? "Dock the map on the right; the view makes room" : "Float the map over the view"}
      >{mode === "over" ? "Pin" : "Pop over"}</button
    >
    <button onclick={onclose} title="Close the map (Esc, Alt+M)">Esc</button>
  </header>
  {#if !attached}
    <p class="msg">No brain attached: the map needs one (<code>wayfarer brain</code>).</p>
  {:else if !session}
    <p class="msg">No character.</p>
  {:else if missing === "no places"}
    <div class="old">
      <MapPanel
        {session}
        view={oldView}
        {character}
        {attached}
        onwalk={(id, map, room, stopShort) => onwalk(id, map, room, stopShort)}
        {onstop}
        {loops}
        {onloops}
        {onwalkloop}
        {onrunloop}
        {onsaveloop}
        {ondeleteloop}
        {found}
        {onfind}
        {onlook}
        {goAsked}
        following={leader}
        note={OLD_PACK}
        fightTick={false}
      />
    </div>
  {:else if !known}
    <p class="msg">position unknown: re-sync or look</p>
  {:else}
    {#if locked}
      <p class="msg locked">{locked}</p>
    {/if}
    <GoBox
      {session}
      {character}
      {found}
      {onfind}
      onwalk={(id, map, room, stopShort) => onwalk(id, map, room, stopShort)}
      onlook={look}
      onchoose={choose}
      {goAsked}
      {locked}
      {base}
      onstage={stageRow}
      placeholder="a room, shop, trainer or monster, or map:room"
    />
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
    <!-- A press on the map takes the keys, so Esc closes its card. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="area" onpointerdown={() => panelEl?.focus({ preventScroll: true })}>
      {#if sheet && onSheet}
        <MapCanvas
          {sheet}
          bind:view
          marks={onSheet}
          {loop}
          {barred}
          selected={card?.kind === "room" ? card.index : -1}
          selectedMark={card?.kind === "exit" ? card.mark : null}
          bind:width
          bind:height
          bind:drawMs
          bind:drawn
          label="Map of {sheet.name} around {who}"
          onroom={openRoom}
          {onmark}
          {ondouble}
          onempty={() => (opened = null)}
          onmanual={() => {
            following = false;
            cancelAnimationFrame(anim);
          }}
          {onhover}
        />
        {#if tip && !card}
          <div class="tip" style:left="{Math.min(tip.x + 12, width - 200)}px" style:top="{tip.y + 14}px">{tip.text}</div>
        {/if}
        {#if card?.kind === "room"}
          <div class="cardbox" style={cardStyle(card)}>
            <RoomCard
              card={roomCard}
              fallback={`${card.key.map}:${card.key.room}`}
              {who}
              here={card.index === here && !away}
              lair={!!(sheet.flags[card.index] & ROOM_BOSS) || !!roomCard?.lair}
              {locked}
              base={base?.name ?? null}
              ongo={(stopShort) => card?.kind === "room" && walk(card.key, stopShort)}
              onstage={() => card?.kind === "room" && stageRoom(card.key, roomCard?.name ?? `${card.key.map}:${card.key.room}`)}
              oncentre={() => card?.kind === "room" && centreRoom(card.index, true)}
              onexit={chip}
              onclose={() => (opened = null)}
            />
          </div>
        {:else if card?.kind === "exit"}
          <div class="cardbox" style={cardStyle(card)}>
            <ExitCard
              card={exitCard}
              fallback={card.mark ? `${capital(markWords(card.mark.mark))}, ${wayWord(card.dir)}` : capital(wayWord(card.dir))}
              {who}
              {locked}
              {showLabel}
              fromHere={!away && here >= 0 && sheet.map[here] === card.from.map && sheet.room[here] === card.from.room}
              ongo={() => exitTo && walk(exitCard?.to ?? exitTo.key)}
              onshort={() => card?.kind === "exit" && walk(card.from, false)}
              onshow={exitShow}
              onclose={() => (opened = null)}
            />
          </div>
        {/if}
      {:else if missingText}
        <p class="msg">{missingText}</p>
      {:else}
        <p class="msg">Fetching the map from the brain…</p>
      {/if}
    </div>
    <div class="controls">
      <div class="zoom" role="group" aria-label="Zoom">
        <button aria-label="Zoom out" title="Zoom out (or the wheel, or a pinch)" onclick={() => zoomStep(-1)}>−</button>
        {#each STEPS as s (s.name)}
          <button class:on={step === s.name} aria-pressed={step === s.name} onclick={() => zoomNamed(s.name)}>{s.name}</button>
        {/each}
        <button aria-label="Zoom in" title="Zoom in" onclick={() => zoomStep(1)}>+</button>
      </div>
      <div class="levels" role="group" aria-label="Level">
        <button aria-label="Level down" disabled={!levelDown} onclick={() => changeLevel(-1)}>▼</button>
        <span class="level" title="The level shown; the ones above and below show faintly"
          >Level {view.level}{hereLevel !== undefined && hereLevel !== view.level ? ` (${who} on ${hereLevel})` : ""}</span
        >
        <button aria-label="Level up" disabled={!levelUp} onclick={() => changeLevel(1)}
          >▲</button
        >
      </div>
      <button class="centre" class:on={following && !away} onclick={centre} title="Back to {who}, following as it moves">Centre</button>
      <span class="stats" title="The zoom, the rooms drawn one by one, and the last frame's time"
        >{Math.round(view.scale * 10) / 10} px a room · {drawn} rooms · {drawMs.toFixed(1)} ms</span
      >
    </div>
    <WalkBar {session} {character} {roomName} {onstop}>
      {#snippet idle()}
        <span class="dim">Click a room or a marked exit for its card; a double click on a room walks there.</span>
      {/snippet}
    </WalkBar>
  {/if}
</section>

<style>
  .panel {
    outline: none;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    color: var(--text);
    background: var(--surface-panel);
    font-family: var(--font-ui);
    font-size: var(--size-small);
    line-height: 18px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-bottom: var(--border-panel) var(--line);
  }
  header.movable {
    cursor: move;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: var(--radius);
    background: var(--state-off);
  }
  .dot.on {
    background: var(--accent);
  }
  .title {
    color: var(--text-strong);
    font-weight: 600;
  }
  .where {
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .room {
    flex: none;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .room.unsure {
    color: var(--state-warning);
  }
  .grow {
    flex: 1;
  }
  .msg {
    margin: 1em;
    color: var(--text-dim);
  }
  .msg.locked {
    margin: 2px 10px;
    color: var(--accent);
  }
  .old {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    font-family: var(--font-terminal);
    line-height: 16px;
  }
  .area {
    position: relative;
    flex: 1;
    min-height: 120px;
    overflow: hidden;
  }
  .cardbox {
    position: absolute;
    z-index: 2;
    max-width: calc(100% - 8px);
  }
  .tip {
    position: absolute;
    z-index: 1;
    pointer-events: none;
    padding: 2px 8px;
    color: var(--text);
    background: var(--surface-overlay);
    border: var(--border-panel) var(--line-strong);
    border-radius: var(--radius-small);
    white-space: nowrap;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    padding: 6px 10px;
    border-top: var(--border-panel) var(--line);
  }
  .zoom,
  .levels {
    display: flex;
    align-items: center;
    gap: 3px;
  }
  .level {
    color: var(--text-strong);
    padding: 0 4px;
  }
  .stats {
    color: var(--text-dim);
    font-family: var(--font-mono);
    font-size: 11px;
  }
  button {
    font: inherit;
    padding: 1px 8px;
    color: var(--text-on-raised);
    background: var(--surface-raised);
    border: 1px solid var(--line);
    border-radius: var(--radius-small);
    cursor: pointer;
  }
  button:disabled {
    color: var(--text-dim);
    cursor: default;
  }
  button.on {
    color: var(--accent);
    border-color: var(--accent);
  }
  .dim {
    color: var(--text-dim);
  }
  code {
    color: var(--text);
  }
</style>
