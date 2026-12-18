// The map panel's words and loops (docs/web-ui.md, "The map"): the walk bar, the loops list's
// lines and the loop the map draws, the map's colours and the radii the gateway client asks
// with. The sheet itself is drawn by sheet-draw.ts.

import type { Bot, LoopStop, RoomKey, ToClient, Walking } from "../proto";

export type MapView = Extract<ToClient, { type: "map_view" }>;
export type Loops = Extract<ToClient, { type: "loops" }>;

/** The area a `loops_request` asks about: the rooms within this many steps of the character. */
export const LOOP_RADIUS = 8;

/** The radius a `map_request` asks for, and the most it ever asks for (C-022's review). The
 * page no longer asks for a `map_view`; the client keeps the request for the protocol. */
export const MAP_RADIUS = 15;
export const MAX_MAP_RADIUS = 30;

/** A radius fit to send: whole steps from 1 to `MAX_MAP_RADIUS`, `MAP_RADIUS` if not a number. */
export function clampRadius(radius: number | undefined): number {
  if (radius === undefined || !Number.isFinite(radius)) return MAP_RADIUS;
  return Math.min(MAX_MAP_RADIUS, Math.max(1, Math.round(radius)));
}

/** The colours the map draws in, by what they mark; each theme gives its own (`--map-*` tokens,
 * read by `mapColours` in theme.ts). */
export interface MapColours {
  /** Behind everything. */
  background: string;
  /** Inside a room's box. */
  room: string;
  /** Inside the box of a room that spawns monsters. */
  spawn: string;
  /** An exit with a visited room at either end, and a visited room's box. */
  exit: string;
  /** An exit between unvisited rooms, and an unvisited room's box. */
  exitDim: string;
  /** The `+` on a door. */
  door: string;
  /** The believed room's box. */
  here: string;
  /** The hovered room, ▲ and ▼, and the running loop's stop. */
  mark: string;
  /** A loop drawn, a room's kind letter, a candidate room, a loop's stop numbers. */
  loop: string;
  /** The route and its step numbers. */
  route: string;
}

export const keyOf = (k: RoomKey): string => `${k.map}:${k.room}`;
/** A room staged to go into a loop the player is making, and the stop it goes after. */
export interface StagedStop {
  map: number;
  room: number;
  name: string;
  /** After the loop's stop this many (1-based, as listed; 0 puts it first); the end when null. */
  after: number | null;
}

/**
 * The loop's stops with the staged rooms put in, as `save_loop` takes them. Each goes after the
 * stop it names, counted in the loop as listed, so adding one does not shift another; several
 * after the same stop keep their order; a number past the end, or none, is the end.
 */
export function insertStops(base: RoomKey[], adds: StagedStop[]): RoomKey[] {
  const key = (s: StagedStop): RoomKey => ({ map: s.map, room: s.room });
  const after = (n: number) => adds.filter((a) => a.after === n).map(key);
  const out: RoomKey[] = after(0);
  base.forEach((stop, i) => {
    out.push({ map: stop.map, room: stop.room }, ...after(i + 1));
  });
  out.push(...adds.filter((a) => a.after === null || a.after > base.length).map(key));
  return out;
}

/** A generated loop's size: `3 stops, 4 steps, 1 door`. */
export function loopText(l: { stops: unknown[]; steps: number; doors?: number }): string {
  const n = (k: number, one: string) => `${k} ${one}${k === 1 ? "" : "s"}`;
  const parts = [n(l.stops.length, "stop"), n(l.steps, "step")];
  if (l.doors) parts.push(n(l.doors, "door"));
  return parts.join(", ");
}

/** How long ago an RFC 3339 time was: `just now`, `5 m ago`, `2 h 10 m ago`, `3 d ago`. */
export function agoText(at: string, now = Date.now()): string {
  const minutes = Math.floor((now - Date.parse(at)) / 60000);
  if (!(minutes >= 1)) return "just now";
  if (minutes >= 2880) return `${Math.floor(minutes / 1440)} d ago`;
  return `${minutesText(minutes)} ago`;
}

/** Minutes as `1 h 20 m`, `2 h`, `45 m`. */
export function minutesText(minutes: number): string {
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  if (h === 0) return `${m} m`;
  return m === 0 ? `${h} h` : `${h} h ${m} m`;
}

/**
 * A loop stop's tooltip: what spawns there, how soon it is back after a kill, and for a boss
 * whether it should be up (the character's own kills; other players kill bosses too).
 */
export function stopTip(s: LoopStop): string {
  const what = s.monsters.length > 0 ? s.monsters.join(", ") : "nothing listed";
  const back = s.arena ? "arena: back at once" : `back ${s.regen > 0 ? s.regen : 5} m after a kill`;
  const bosses = (s.bosses ?? []).map((b) =>
    b.up_in_minutes === undefined
      ? `${b.name} should be up`
      : `${b.name} should be up in ${minutesText(b.up_in_minutes)}`,
  );
  return `${what}; ${s.lair ? "lair, " : ""}${back}${bosses.length > 0 ? `; ${bosses.join("; ")}` : ""}`;
}

/** The route bar's line: the walker's commands still to type, `n, n, e, borrow skiff`. */
export function walkText(walking: Walking | undefined): string {
  return walking?.commands?.join(", ") ?? "";
}

/**
 * The walk bar (C-087): the leg the walker is on, or, between legs of a Go to (the bot stopped
 * to fight, or plans the next leg), the last leg seen for this session, so the destination,
 * the steps, the directions and the stop button stay. `paused` says why no leg is on: the
 * bot's narration ("Fight: nasty ankheg"). Undefined: nothing to show, no Go to and no walk.
 */
export interface WalkBar {
  /** The destination's name. */
  name: string;
  /** The leg on now, or the last one seen; absent before the first leg of a Go to. */
  walking?: Walking;
  /** No leg is on: what the bot is doing instead. */
  paused?: string;
}

export function walkBar(walking: Walking | undefined, bot: Bot | undefined, last: Walking | undefined): WalkBar | undefined {
  if (walking) return { name: walking.name, walking };
  const journey = bot && bot.state !== "stopped" ? bot.journey : undefined;
  if (!journey) return undefined;
  return { name: last?.name ?? journey.name, walking: last, paused: bot?.narration || "planning the next leg" };
}

/** The loop bar under the map while the bot runs a loop (C-092). */
export interface LoopBar {
  /** "Loop Gate". */
  name: string;
  /** "stop 2/9". */
  progress: string;
  /** The stop's room name, when known. */
  stop?: string;
  /** The leg on the way to it. */
  walking?: Walking;
}

/** The running loop's bar: where it is on the loop, and the leg to its stop when one is on. */
export function loopBar(bot: Bot | undefined, walking: Walking | undefined, name: (k: RoomKey) => string | undefined): LoopBar | undefined {
  const task = bot && bot.state !== "stopped" ? bot.task : undefined;
  if (!task || bot?.journey) return undefined;
  const at = task.stops[task.stop];
  return {
    name: `Loop ${task.loop_name}`,
    progress: `stop ${task.stop + 1}/${task.stops.length}`,
    stop: at ? name(at) : undefined,
    walking,
  };
}

// ---------------------------------------------------------------------------------------------
// The loops list's picks, as the map draws them

/** A loop as a map draws it: every room it passes and its stops; for the loop the bot runs,
 * the stop it is at and its unticked stops. */
export interface LoopShape {
  path: RoomKey[];
  stops: RoomKey[];
  /** For the loop the bot runs: the stop it is at or walking to (from 0). */
  at?: number;
  /** For the loop the bot runs: its unticked stops (C-092). */
  skip?: RoomKey[];
}

/** A listed loop's shape (a generated loop's id, a player's `custom:` id, or `mm:` and a
 * MegaMud file). */
export function loopShape(loops: Loops | undefined, id: string | null): LoopShape | null {
  if (!id || !loops) return null;
  const g = loops.generated.find((l) => l.id === id) ?? (loops.custom ?? []).find((l) => l.id === id);
  if (g) return { path: g.path, stops: g.stops.map((s) => ({ map: s.map, room: s.room })) };
  const m = loops.megamud.find((l) => `mm:${l.file}` === id);
  return m ? { path: m.path, stops: m.stops.map((s) => ({ map: s.map, room: s.room })) } : null;
}

/** The picked loop as a base for one of the player's own: the id `save_loop` records, its name
 * and its stops. */
export function loopBase(
  loops: Loops | undefined,
  picked: string | null,
): { id: string; name: string; stops: LoopStop[] } | null {
  if (!picked || !loops) return null;
  const g = loops.generated.find((l) => l.id === picked) ?? (loops.custom ?? []).find((l) => l.id === picked);
  if (g) return { id: g.id, name: g.name, stops: g.stops };
  const m = loops.megamud.find((l) => `mm:${l.file}` === picked);
  return m ? { id: m.file, name: m.description || m.file, stops: m.stops } : null;
}

/** The bot's loop task while it is not stopped. */
export function runningTask(bot: Bot | undefined): Bot["task"] | undefined {
  return bot && bot.state !== "stopped" ? bot.task : undefined;
}

/** Whether the listed loop `id` is the one the bot runs. */
export function isRunningLoop(task: Bot["task"] | undefined, id: string | null): boolean {
  return !!task && !!id && (id === task.loop_id || id === `mm:${task.loop_id}`);
}

/**
 * The loop a map draws: the one hovered or picked in the list, else the one the bot runs, its
 * stop marked (C-092): its listed shape, else its stops alone.
 */
export function drawnLoop(
  loops: Loops | undefined,
  hover: string | null,
  picked: string | null,
  task: Bot["task"] | undefined,
): LoopShape | null {
  const id = hover ?? picked;
  if (id && !isRunningLoop(task, id)) return loopShape(loops, id);
  if (!task) return null;
  const shape = loopShape(loops, task.loop_id) ?? loopShape(loops, `mm:${task.loop_id}`) ?? { path: [], stops: task.stops };
  return { ...shape, at: task.stop, skip: task.skip };
}
