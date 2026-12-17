// The new map panel's sheet (C-171, docs/web-ui.md "The map"): a `map_sheet` from the brain
// indexed once, the view over it (scale, origin, level), what a view shows and at what detail,
// and what is under a point. All pure, so the tests drive it on a made sheet of any size; the
// drawing is lib/sheet-draw.ts.
//
// A sheet never changes while the world pack is the same, so it is indexed once and kept; a
// move of the character changes only the marks (`MapMarks`), never this.

import type { MapMarks, MapSheet, RoomKey, SheetArea } from "../proto";

/** Directions by the sheet's `dir` code: N S E W NE NW SE SW U D. */
export const DIRS = ["n", "s", "e", "w", "ne", "nw", "se", "sw", "u", "d"] as const;
export const DIR_WORDS = ["north", "south", "east", "west", "northeast", "northwest", "southeast", "southwest", "up", "down"];
const DX = [0, 0, 1, -1, 1, -1, 1, -1, 0, 0];
const DY = [-1, 1, 0, 0, -1, -1, 1, 1, 0, 0];
/** The direction back. */
export const OPPOSITE_DIR = [1, 0, 3, 2, 7, 6, 5, 4, 9, 8];
export const UP = 8;
export const DOWN = 9;

/** An exit's mark (`MARK_` in wayfarer-proto). */
export const MARK_NONE = 0;
export const MARK_DOOR = 1;
export const MARK_LOCKED = 2;
export const MARK_HIDDEN = 3;
export const MARK_PHRASE = 4;
export const MARK_GATE = 5;

/** A room's kind code: 0 none, 1 shop, 2 trainer, 3 bank, 4 arena, 5 lair. */
export const KIND_SHOP = 1;
export const KIND_TRAINER = 2;
export const KIND_BANK = 3;
export const KIND_ARENA = 4;
/** A room's flags. */
export const ROOM_SPAWNS = 1;
export const ROOM_BOSS = 2;

/** `"map/room"`, as the marks' `visited` keys rooms. */
export const roomKey = (map: number, room: number): string => `${map}/${room}`;

/** A cell as one number: x and y within ±2^15, the level within ±2^9. */
function cellKey(x: number, y: number, level: number): number {
  return ((level + 512) * 65536 + (y + 32768)) * 65536 + (x + 32768);
}

/** Rooms are bucketed by squares of this many cells, per level, for culling. */
const BUCKET = 16;
function bucketKey(bx: number, by: number): number {
  return (by + 32768) * 65536 + (bx + 32768);
}

/** A sheet indexed for drawing and hit testing. Rooms by their index in the sheet's `rooms`. */
export interface SheetIndex {
  id: number;
  name: string;
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
  /** The levels that have rooms, lowest first. */
  levels: number[];
  n: number;
  map: Int32Array;
  room: Int32Array;
  x: Int32Array;
  y: Int32Array;
  level: Int32Array;
  kind: Uint8Array;
  flags: Uint8Array;
  /** Bit 1: an exit up that fits; bit 2: an exit down. */
  vertical: Uint8Array;
  byKey: Map<string, number>;
  byCell: Map<number, number>;
  /** level → bucket → rooms. */
  buckets: Map<number, Map<number, number[]>>;
  /** Per level: the rooms on it. */
  perLevel: Map<number, number>;
  exits: {
    from: Int32Array;
    to: Int32Array;
    dir: Uint8Array;
    type: Uint8Array;
    mark: Uint8Array;
    oneWay: Uint8Array;
  };
  /** The exits touching each room: `adj.slice(adjStart[i], adjStart[i + 1])`. */
  adjStart: Int32Array;
  adj: Int32Array;
  misfits: MapSheet["misfits"];
  /** The misfits of each room: `misAdj.slice(misStart[i], misStart[i + 1])`. */
  misStart: Int32Array;
  misAdj: Int32Array;
  /** Biggest first. */
  areas: SheetArea[];
}

/** Index a `map_sheet` (one with `missing` gives an empty sheet). */
export function indexSheet(s: MapSheet): SheetIndex {
  const n = s.rooms.length;
  const map = new Int32Array(n);
  const room = new Int32Array(n);
  const x = new Int32Array(n);
  const y = new Int32Array(n);
  const level = new Int32Array(n);
  const kind = new Uint8Array(n);
  const flags = new Uint8Array(n);
  const byKey = new Map<string, number>();
  const byCell = new Map<number, number>();
  const buckets = new Map<number, Map<number, number[]>>();
  const perLevel = new Map<number, number>();
  for (let i = 0; i < n; i++) {
    const r = s.rooms[i];
    map[i] = r[0];
    room[i] = r[1];
    x[i] = r[2];
    y[i] = r[3];
    level[i] = r[4];
    kind[i] = r[5];
    flags[i] = r[6];
    byKey.set(roomKey(r[0], r[1]), i);
    byCell.set(cellKey(r[2], r[3], r[4]), i);
    let lv = buckets.get(r[4]);
    if (!lv) buckets.set(r[4], (lv = new Map()));
    const bk = bucketKey(Math.floor(r[2] / BUCKET), Math.floor(r[3] / BUCKET));
    const b = lv.get(bk);
    if (b) b.push(i);
    else lv.set(bk, [i]);
    perLevel.set(r[4], (perLevel.get(r[4]) ?? 0) + 1);
  }
  const m = s.exits.length;
  const exits = {
    from: new Int32Array(m),
    to: new Int32Array(m),
    dir: new Uint8Array(m),
    type: new Uint8Array(m),
    mark: new Uint8Array(m),
    oneWay: new Uint8Array(m),
  };
  const vertical = new Uint8Array(n);
  const degree = new Int32Array(n + 1);
  for (let e = 0; e < m; e++) {
    const [from, to, dir, type, mark, oneWay] = s.exits[e];
    exits.from[e] = from;
    exits.to[e] = to;
    exits.dir[e] = dir;
    exits.type[e] = type;
    exits.mark[e] = mark;
    exits.oneWay[e] = oneWay;
    degree[from]++;
    if (to !== from) degree[to]++;
    if (dir === UP) {
      vertical[from] |= 1;
      if (!oneWay) vertical[to] |= 2;
    } else if (dir === DOWN) {
      vertical[from] |= 2;
      if (!oneWay) vertical[to] |= 1;
    }
  }
  const adjStart = prefix(degree, n);
  const adj = new Int32Array(adjStart[n]);
  const fill = adjStart.slice(0, n);
  for (let e = 0; e < m; e++) {
    adj[fill[exits.from[e]]++] = e;
    if (exits.to[e] !== exits.from[e]) adj[fill[exits.to[e]]++] = e;
  }
  const misDegree = new Int32Array(n + 1);
  for (const f of s.misfits) misDegree[f[0]]++;
  const misStart = prefix(misDegree, n);
  const misAdj = new Int32Array(misStart[n]);
  const misFill = misStart.slice(0, n);
  s.misfits.forEach((f, k) => {
    misAdj[misFill[f[0]]++] = k;
  });
  return {
    id: s.sheet,
    name: s.name,
    minX: s.min_x,
    minY: s.min_y,
    maxX: s.max_x,
    maxY: s.max_y,
    levels: [...perLevel.keys()].sort((a, b) => a - b),
    n,
    map,
    room,
    x,
    y,
    level,
    kind,
    flags,
    vertical,
    byKey,
    byCell,
    buckets,
    perLevel,
    exits,
    adjStart,
    adj,
    misfits: s.misfits,
    misStart,
    misAdj,
    areas: [...s.areas].sort((a, b) => b.rooms - a.rooms || a.name.localeCompare(b.name)),
  };
}

/** Counts to start offsets: `out[i]` is the sum of `count[0..i)`, `out[n]` the total. */
function prefix(count: Int32Array, n: number): Int32Array {
  const out = new Int32Array(n + 1);
  for (let i = 0; i < n; i++) out[i + 1] = out[i] + count[i];
  return out;
}

/** A room's index by `{map, room}`, or -1. */
export function indexOf(s: SheetIndex, k: RoomKey | undefined | null): number {
  return k ? (s.byKey.get(roomKey(k.map, k.room)) ?? -1) : -1;
}

/** The room at a cell, or -1. */
export function roomInCell(s: SheetIndex, x: number, y: number, level: number): number {
  return s.byCell.get(cellKey(x, y, level)) ?? -1;
}

// ---------------------------------------------------------------------------------------------
// The view

/** What the panel shows: pixels per cell, the cell at the canvas' top left corner (cells are
 * centred on whole numbers), and the level. */
export interface SheetView {
  scale: number;
  ox: number;
  oy: number;
  level: number;
}

export const MIN_SCALE = 0.25;
export const MAX_SCALE = 96;

/** The named zoom steps, closest first: pixels per cell. */
export const STEPS = [
  { name: "Close", scale: 64 },
  { name: "Room", scale: 36 },
  { name: "Street", scale: 18 },
  { name: "Area", scale: 8 },
  { name: "Region", scale: 3 },
  { name: "Far", scale: 1 },
] as const;
export type StepName = (typeof STEPS)[number]["name"];

export function clampScale(scale: number): number {
  return Math.min(MAX_SCALE, Math.max(MIN_SCALE, scale));
}

/** Where a cell's centre is on the canvas. */
export function toScreen(v: SheetView, x: number, y: number): [number, number] {
  return [(x - v.ox) * v.scale, (y - v.oy) * v.scale];
}

/** The point of the sheet (in cells) under a canvas point. */
export function toWorld(v: SheetView, px: number, py: number): [number, number] {
  return [v.ox + px / v.scale, v.oy + py / v.scale];
}

/** The view zoomed to `scale` (clamped) about the canvas point (px, py), which stays still. */
export function zoomTo(v: SheetView, scale: number, px: number, py: number): SheetView {
  const s = clampScale(scale);
  const [wx, wy] = toWorld(v, px, py);
  return { ...v, scale: s, ox: wx - px / s, oy: wy - py / s };
}

/** The view zoomed by `factor` about (px, py). */
export function zoomBy(v: SheetView, factor: number, px: number, py: number): SheetView {
  return zoomTo(v, v.scale * factor, px, py);
}

/** The view with the cell (x, y) in the middle of a `w` by `h` canvas. */
export function centreOn(v: SheetView, x: number, y: number, w: number, h: number): SheetView {
  return { ...v, ox: x - w / 2 / v.scale, oy: y - h / 2 / v.scale };
}

/** The view panned by (dx, dy) pixels. */
export function panBy(v: SheetView, dx: number, dy: number): SheetView {
  return { ...v, ox: v.ox - dx / v.scale, oy: v.oy - dy / v.scale };
}

/** The zoom factor of a wheel event's `deltaY` (pixels; a line is about 16). Continuous: a
 * notch of a mouse wheel (100) is about ×1.16, a trackpad's small deltas are small steps. */
export function wheelFactor(deltaY: number, deltaMode = 0): number {
  const px = deltaMode === 1 ? deltaY * 16 : deltaMode === 2 ? deltaY * 400 : deltaY;
  return Math.exp(-Math.max(-300, Math.min(300, px)) * 0.0015);
}

/** The named step nearest a scale (by ratio). */
export function nearestStep(scale: number): StepName {
  let best: StepName = STEPS[0].name;
  let d = Infinity;
  for (const s of STEPS) {
    const e = Math.abs(Math.log(scale / s.scale));
    if (e < d) {
      d = e;
      best = s.name;
    }
  }
  return best;
}

/** The next named step in or out (`dir` +1 closer, -1 farther) from a scale. */
export function stepFrom(scale: number, dir: 1 | -1): number {
  const scales = STEPS.map((s) => s.scale);
  if (dir > 0) return scales.filter((s) => s > scale * 1.01).at(-1) ?? clampScale(scale * 1.6);
  return scales.find((s) => s < scale / 1.01) ?? clampScale(scale / 1.6);
}

/** The Far step's scale: the whole sheet in view, and never closer than halfway between Region
 * and Far, so the steps stay in order. */
export function farScale(s: SheetIndex, w: number, h: number): number {
  return Math.min(fitScale(s, w, h), 2);
}

/** The scale that shows the whole sheet in a `w` by `h` canvas, with a margin. */
export function fitScale(s: SheetIndex, w: number, h: number): number {
  const cw = s.maxX - s.minX + 3;
  const ch = s.maxY - s.minY + 3;
  return clampScale(Math.min(w / cw, h / ch));
}

/** The level `step` levels up (+) or down (-) from `level` among those with rooms; the same
 * level at either end. */
export function stepLevel(s: SheetIndex, level: number, step: number): number {
  const i = s.levels.indexOf(level);
  if (i < 0) {
    // Not a level with rooms: the nearest one that way.
    const next = step > 0 ? s.levels.find((l) => l > level) : [...s.levels].reverse().find((l) => l < level);
    return next ?? level;
  }
  return s.levels[Math.max(0, Math.min(s.levels.length - 1, i + step))];
}

// ---------------------------------------------------------------------------------------------
// What a view shows

/**
 * How a view is drawn. Zooming is continuous: a room is a square `ROOM_SIDE` of its cell at any
 * scale, so nothing rearranges; what changes is how much is drawn on each.
 *
 * - `squares`: each room a square with its outline, the exits as lines, the marks on special
 *   exits from `MARK_MIN`, glyphs (a skull on a lair, a shop's letter, up and down) from
 *   `GLYPH_MIN`. At most `MAX_SQUARES` rooms.
 * - `dots`: the rooms filled in one pass, the exits as hair lines, no marks.
 * - `picture`: the level drawn once to an offscreen picture and scaled.
 */
export type Detail = "squares" | "dots" | "picture";

/** A room's square is this share of its cell. */
export const ROOM_SIDE = 0.62;
/** Below this many pixels a cell, rooms are dots. */
export const SQUARE_MIN = 5;
/** Below this, the picture. */
export const PICTURE_BELOW = 1.6;
/** The marks on special exits, from this scale. */
export const MARK_MIN = 12;
/** Glyphs in rooms, from this scale. */
export const GLYPH_MIN = 16;
/** Area names, below this scale. */
export const LABELS_BELOW = 10;
export const MAX_SQUARES = 6000;
export const MAX_DOTS = 20000;
export const MAX_LINES = 24000;
export const MAX_MARKS = 2000;
export const MAX_LABELS = 30;
/** The pixels per cell the picture is drawn at, at most, and its largest side. */
export const PICTURE_SCALE = 2;
export const PICTURE_MAX = 4096;

/** A marked exit as the view draws it and a click finds it. */
export interface ExitMark {
  /** The sheet point it is drawn at, in cells. */
  x: number;
  y: number;
  /** The room it belongs to and the way out of it (what `map_exit_request` asks by). */
  from: number;
  dir: number;
  mark: number;
  barred: boolean;
  /** A misfit: drawn as a marker only. */
  misfit: boolean;
  /** Where it leads: a room key, and its sheet (0: a room with no place). */
  to: RoomKey;
  toSheet: number;
}

export interface Label {
  name: string;
  x: number;
  y: number;
  rooms: number;
}

export interface DrawPlan {
  detail: Detail;
  /** Rooms of the level shown, in view. */
  rooms: number[];
  /** Rooms of the levels above and below, in view, drawn faintly (none with the picture). */
  faint: number[];
  /** Exits drawn as lines: both rooms on the level shown, not up or down. */
  lines: number[];
  marks: ExitMark[];
  labels: Label[];
}

/** The rooms of `level` whose cells are within the view's box, grown by `pad` cells. */
export function roomsInView(s: SheetIndex, v: SheetView, w: number, h: number, level: number, pad = 1): number[] {
  const lv = s.buckets.get(level);
  if (!lv) return [];
  const x0 = Math.max(v.ox - pad, s.minX - 1);
  const y0 = Math.max(v.oy - pad, s.minY - 1);
  const x1 = Math.min(v.ox + w / v.scale + pad, s.maxX + 1);
  const y1 = Math.min(v.oy + h / v.scale + pad, s.maxY + 1);
  if (x1 < x0 || y1 < y0) return [];
  const out: number[] = [];
  const bx0 = Math.floor(x0 / BUCKET);
  const bx1 = Math.floor(x1 / BUCKET);
  const by0 = Math.floor(y0 / BUCKET);
  const by1 = Math.floor(y1 / BUCKET);
  for (let by = by0; by <= by1; by++) {
    for (let bx = bx0; bx <= bx1; bx++) {
      const b = lv.get(bucketKey(bx, by));
      if (!b) continue;
      const whole = bx > bx0 && bx < bx1 && by > by0 && by < by1;
      for (const i of b) {
        if (whole || (s.x[i] >= x0 && s.x[i] <= x1 && s.y[i] >= y0 && s.y[i] <= y1)) out.push(i);
      }
    }
  }
  return out;
}

/** The detail a view is drawn at, given how many rooms of its level it has in view. */
export function detailFor(scale: number, inView: number): Detail {
  if (scale >= SQUARE_MIN && inView <= MAX_SQUARES) return "squares";
  if (scale >= PICTURE_BELOW && inView <= MAX_DOTS) return "dots";
  return "picture";
}

/** The exits the marks bar, as a set of `"map/room/dir"`. */
export function barredSet(marks: MapMarks | undefined): Set<string> {
  return new Set((marks?.barred ?? []).map(([map, room, dir]) => `${map}/${room}/${dir}`));
}

function isBarred(s: SheetIndex, barred: Set<string>, from: number, dir: number): boolean {
  return barred.size > 0 && barred.has(`${s.map[from]}/${s.room[from]}/${dir}`);
}

/** What a view draws: the detail, the rooms and exits in view, the marks and the area names.
 * Bounded whatever the view: see the `MAX_` constants. */
export function plan(s: SheetIndex, v: SheetView, w: number, h: number, barred: Set<string> = new Set()): DrawPlan {
  const rooms = roomsInView(s, v, w, h, v.level);
  const detail = detailFor(v.scale, rooms.length);
  const out: DrawPlan = { detail, rooms: [], faint: [], lines: [], marks: [], labels: [] };
  if (v.scale < LABELS_BELOW) out.labels = labels(s, v, w, h);
  if (detail === "picture") return out;
  out.rooms = rooms;
  for (const l of [v.level - 1, v.level + 1]) {
    if (!s.perLevel.has(l)) continue;
    for (const i of roomsInView(s, v, w, h, l)) {
      if (out.faint.length >= MAX_DOTS) break;
      out.faint.push(i);
    }
  }
  // Each exit once: it is listed under both its rooms.
  const seen = new Uint8Array(s.exits.from.length);
  const marks = detail === "squares" && v.scale >= MARK_MIN;
  for (const i of rooms) {
    for (let k = s.adjStart[i]; k < s.adjStart[i + 1]; k++) {
      const e = s.adj[k];
      if (seen[e]) continue;
      seen[e] = 1;
      const from = s.exits.from[e];
      const to = s.exits.to[e];
      const dir = s.exits.dir[e];
      const sameLevel = s.level[from] === v.level && s.level[to] === v.level;
      if (dir < UP && sameLevel) {
        if (out.lines.length < MAX_LINES) out.lines.push(e);
        if (!marks || out.marks.length >= MAX_MARKS) continue;
        const bar = isBarred(s, barred, from, dir) || (!s.exits.oneWay[e] && isBarred(s, barred, to, OPPOSITE_DIR[dir]));
        if (s.exits.mark[e] === MARK_NONE && !bar) continue;
        // On the line, a little toward the room it is taken from when one-way.
        const t = s.exits.oneWay[e] ? 0.4 : 0.5;
        out.marks.push({
          x: s.x[from] + (s.x[to] - s.x[from]) * t,
          y: s.y[from] + (s.y[to] - s.y[from]) * t,
          from,
          dir,
          mark: s.exits.mark[e],
          barred: bar,
          misfit: false,
          to: { map: s.map[to], room: s.room[to] },
          toSheet: s.id,
        });
      } else if (marks && out.marks.length < MAX_MARKS) {
        // Up or down: a mark at the corner of whichever end is on this level, for a special one.
        const near = s.level[from] === v.level ? from : !s.exits.oneWay[e] && s.level[to] === v.level ? to : -1;
        if (near < 0) continue;
        const d = near === from ? dir : OPPOSITE_DIR[dir];
        const far = near === from ? to : from;
        const bar = isBarred(s, barred, near, d);
        if (s.exits.mark[e] === MARK_NONE && !bar) continue;
        const [dx, dy] = cornerOf(d);
        out.marks.push({
          x: s.x[near] + dx,
          y: s.y[near] + dy,
          from: near,
          dir: d,
          mark: s.exits.mark[e],
          barred: bar,
          misfit: false,
          to: { map: s.map[far], room: s.room[far] },
          toSheet: s.id,
        });
      }
    }
    if (!marks) continue;
    for (let k = s.misStart[i]; k < s.misStart[i + 1] && out.marks.length < MAX_MARKS; k++) {
      const f = s.misfits[s.misAdj[k]];
      const dir = f[1];
      const [dx, dy] = dir >= UP ? cornerOf(dir) : [DX[dir] * 0.46, DY[dir] * 0.46];
      out.marks.push({
        x: s.x[i] + dx,
        y: s.y[i] + dy,
        from: i,
        dir,
        mark: f[6],
        barred: isBarred(s, barred, i, dir),
        misfit: true,
        to: { map: f[2], room: f[3] },
        toSheet: f[4],
      });
    }
  }
  return out;
}

/** Where an up or down mark sits on its room: the upper right corner for up, lower left for down. */
function cornerOf(dir: number): [number, number] {
  return dir === UP ? [0.36, -0.36] : [-0.36, 0.36];
}

/** The area names a view shows on its level: the biggest first, none overlapping another,
 * none off the canvas. A name takes about 7 px a letter and 16 px of height. */
export function labels(s: SheetIndex, v: SheetView, w: number, h: number): Label[] {
  const out: Label[] = [];
  const boxes: [number, number, number, number][] = [];
  for (const a of s.areas) {
    if (out.length >= MAX_LABELS) break;
    if (a.level !== v.level) continue;
    // An area too small to be seen at this scale is not named.
    if (a.rooms * v.scale * v.scale < 400) continue;
    const x = a.x10 / 10;
    const y = a.y10 / 10;
    const [px, py] = toScreen(v, x, y);
    const half = (a.name.length * 7) / 2 + 4;
    const box: [number, number, number, number] = [px - half, py - 9, px + half, py + 9];
    if (box[2] < 0 || box[0] > w || box[3] < 0 || box[1] > h) continue;
    if (boxes.some((b) => b[0] < box[2] && box[0] < b[2] && b[1] < box[3] && box[1] < b[3])) continue;
    boxes.push(box);
    out.push({ name: a.name, x, y, rooms: a.rooms });
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// What is under a point

/** The room of the view's level under a canvas point: the cell it falls in, or, when rooms are
 * small on screen, the nearest within about 8 pixels. -1 for none. */
export function roomAtPoint(s: SheetIndex, v: SheetView, px: number, py: number): number {
  const [wx, wy] = toWorld(v, px, py);
  const cx = Math.round(wx);
  const cy = Math.round(wy);
  const here = roomInCell(s, cx, cy, v.level);
  // At squares the whole cell is the room's; a gap between rooms is still its cell.
  if (here >= 0 && (v.scale >= SQUARE_MIN || Math.hypot(wx - cx, wy - cy) * v.scale <= 8)) return here;
  if (v.scale >= SQUARE_MIN) return -1;
  const r = Math.min(64, Math.ceil(8 / v.scale));
  let best = -1;
  let bestD = Infinity;
  for (let y = cy - r; y <= cy + r; y++) {
    for (let x = cx - r; x <= cx + r; x++) {
      const i = roomInCell(s, x, y, v.level);
      if (i < 0) continue;
      const d = Math.hypot(x - wx, y - wy) * v.scale;
      if (d <= 8 && d < bestD) {
        bestD = d;
        best = i;
      }
    }
  }
  return best;
}

/** The mark of a plan under a canvas point, within `slop` pixels (the nearest). The slop shrinks
 * with the cells: a mark sits about half a cell from its room's centre, so at `MARK_MIN` a fixed
 * 7 px would take clicks meant for the room. */
export function markAtPoint(p: DrawPlan, v: SheetView, px: number, py: number, slop = Math.min(7, v.scale * 0.3)): ExitMark | null {
  let best: ExitMark | null = null;
  let bestD = slop;
  for (const m of p.marks) {
    const [x, y] = toScreen(v, m.x, m.y);
    const d = Math.hypot(x - px, y - py);
    if (d <= bestD) {
      bestD = d;
      best = m;
    }
  }
  return best;
}

// ---------------------------------------------------------------------------------------------
// The character's marks on a sheet

/** The marks as indexes into a sheet: where the character is, the rooms it may be, the walk's
 * route, the loop's stops and the rooms visited. Rooms on another sheet are left out. */
export interface SheetMarks {
  here: number;
  candidates: number[];
  route: number[];
  stops: number[];
  visited: Uint8Array;
}

export function sheetMarks(s: SheetIndex, marks: MapMarks | undefined, visited: Uint8Array | undefined): SheetMarks {
  const on = (ks: RoomKey[] | undefined) => (ks ?? []).map((k) => indexOf(s, k));
  return {
    here: indexOf(s, marks?.at),
    candidates: on(marks?.candidates).filter((i) => i >= 0),
    // Kept with -1 where the walk leaves the sheet, so a line never jumps a gap.
    route: on(marks?.route),
    stops: on(marks?.stops),
    visited: visited ?? new Uint8Array(s.n),
  };
}

/** The rooms visited, as a mask over the sheet's rooms, from the marks' `visited` keys. */
export function visitedMask(s: SheetIndex, visited: MapMarks["visited"]): Uint8Array {
  const out = new Uint8Array(s.n);
  for (const [k, on] of Object.entries(visited ?? {})) {
    if (!on) continue;
    const i = s.byKey.get(k);
    if (i !== undefined) out[i] = 1;
  }
  return out;
}
