// The new map panel's drawing (C-171): a plan from lib/sheet.ts on a 2D canvas. Rooms of one
// look go in one path and are filled at once, so a view of thousands of rooms is a handful of
// calls. No names on the map: a room's name is on its card.

import {
  DIRS,
  GLYPH_MIN,
  KIND_ARENA,
  KIND_BANK,
  KIND_SHOP,
  KIND_TRAINER,
  MARK_DOOR,
  MARK_GATE,
  MARK_HIDDEN,
  MARK_LOCKED,
  MARK_NONE,
  MARK_PHRASE,
  PICTURE_MAX,
  PICTURE_SCALE,
  ROOM_BOSS,
  ROOM_SIDE,
  ROOM_SPAWNS,
  toScreen,
  type DrawPlan,
  type ExitMark,
  type SheetIndex,
  type SheetMarks,
  type SheetView,
} from "./sheet";
import { CLASSIC_MAP, FONT_FAMILY, VGA_THEME } from "./theme";

/** The canvas' colours, read from the theme's tokens (MapCanvas.svelte). */
export interface SheetColours {
  background: string;
  room: string;
  edge: string;
  spawn: string;
  visited: string;
  exit: string;
  exitDim: string;
  door: string;
  locked: string;
  barred: string;
  /** A level gate's mark: apart from barred red and locked yellow. */
  gate: string;
  here: string;
  candidate: string;
  route: string;
  loop: string;
  mark: string;
  shop: string;
  lair: string;
  label: string;
  hover: string;
  font: string;
}

/** Classic's colours, for the tests and a theme that lacks a token. */
export const PLAIN_COLOURS: SheetColours = {
  background: CLASSIC_MAP.background,
  room: CLASSIC_MAP.room,
  edge: CLASSIC_MAP.exitDim,
  spawn: CLASSIC_MAP.spawn,
  visited: CLASSIC_MAP.exitDim,
  exit: CLASSIC_MAP.exit,
  exitDim: CLASSIC_MAP.exitDim,
  door: CLASSIC_MAP.exit,
  locked: CLASSIC_MAP.loop,
  barred: CLASSIC_MAP.door,
  gate: VGA_THEME.brightBlue!,
  here: CLASSIC_MAP.here,
  candidate: CLASSIC_MAP.loop,
  route: CLASSIC_MAP.route,
  loop: CLASSIC_MAP.loop,
  mark: CLASSIC_MAP.mark,
  shop: CLASSIC_MAP.mark,
  lair: CLASSIC_MAP.door,
  label: CLASSIC_MAP.exit,
  hover: CLASSIC_MAP.here,
  font: FONT_FAMILY,
};

/** The loop to draw, as indexes into the sheet (-1 off it). */
export interface SheetLoop {
  path: number[];
  stops: number[];
  /** The stop the bot is at or walking to, for the loop it runs. */
  at?: number;
  /** Its unticked stops, by their index in `stops`. */
  skip?: Set<number>;
}

/** The level drawn once, to be scaled far out. */
export interface Picture {
  image: CanvasImageSource;
  /** Pixels per cell it was drawn at, and the cell at its top left corner. */
  scale: number;
  ox: number;
  oy: number;
}

export interface DrawInput {
  sheet: SheetIndex;
  view: SheetView;
  width: number;
  height: number;
  plan: DrawPlan;
  marks: SheetMarks;
  loop?: SheetLoop | null;
  hover?: number;
  /** The room or mark whose card is open. */
  selected?: number;
  selectedMark?: ExitMark | null;
  picture?: Picture | null;
}

type Ctx = Pick<
  CanvasRenderingContext2D,
  | "fillStyle"
  | "strokeStyle"
  | "lineWidth"
  | "globalAlpha"
  | "font"
  | "textAlign"
  | "textBaseline"
  | "lineCap"
  | "lineJoin"
  | "fillRect"
  | "strokeRect"
  | "beginPath"
  | "closePath"
  | "moveTo"
  | "lineTo"
  | "rect"
  | "arc"
  | "fill"
  | "stroke"
  | "fillText"
  | "strokeText"
  | "setLineDash"
  | "drawImage"
  | "save"
  | "restore"
  | "imageSmoothingEnabled"
>;

/** Draw a view. Returns how many rooms it drew one by one (squares or dots). */
export function drawSheet(ctx: Ctx, d: DrawInput, c: SheetColours): number {
  const { sheet: s, view: v, plan: p } = d;
  ctx.fillStyle = c.background;
  ctx.fillRect(0, 0, d.width, d.height);
  const side = v.scale * ROOM_SIDE;
  if (p.detail === "picture") {
    if (d.picture) drawImage(ctx, d.picture, v);
  } else {
    drawFaint(ctx, s, v, p.faint, side, c);
    drawLines(ctx, s, v, d, c);
    drawRooms(ctx, s, v, d, side, c);
    if (p.detail === "squares") {
      if (v.scale >= GLYPH_MIN) drawGlyphs(ctx, s, v, p.rooms, side, c);
      drawMarks(ctx, s.id, v, p.marks, d.selectedMark ?? null, c);
    }
  }
  drawLabels(ctx, v, p, c);
  drawOverlays(ctx, d, side, c);
  return p.rooms.length;
}

function drawImage(ctx: Ctx, pic: Picture, v: SheetView) {
  const k = v.scale / pic.scale;
  const [x, y] = toScreen(v, pic.ox, pic.oy);
  const img = pic.image as { width: number; height: number };
  ctx.save();
  ctx.imageSmoothingEnabled = k < 1;
  ctx.drawImage(pic.image, x, y, img.width * k, img.height * k);
  ctx.restore();
}

function drawFaint(ctx: Ctx, s: SheetIndex, v: SheetView, rooms: number[], side: number, c: SheetColours) {
  if (rooms.length === 0) return;
  const q = Math.max(1, side * 0.7);
  ctx.save();
  ctx.globalAlpha = 0.28;
  ctx.fillStyle = c.exitDim;
  ctx.beginPath();
  const [k, ox, oy, h] = [v.scale, v.ox, v.oy, q / 2];
  for (const i of rooms) ctx.rect((s.x[i] - ox) * k - h, (s.y[i] - oy) * k - h, q, q);
  ctx.fill();
  ctx.restore();
}

function drawLines(ctx: Ctx, s: SheetIndex, v: SheetView, d: DrawInput, c: SheetColours) {
  const lines = d.plan.lines;
  if (lines.length === 0) return;
  const squares = d.plan.detail === "squares";
  const half = (v.scale * ROOM_SIDE) / 2;
  ctx.save();
  ctx.lineCap = "butt";
  ctx.lineWidth = squares ? Math.max(1, Math.min(2.5, v.scale / 16)) : 1;
  ctx.globalAlpha = squares ? 1 : 0.55;
  // Plain lines in one pass, hidden ones dashed in another.
  for (const hidden of [false, true]) {
    ctx.strokeStyle = squares ? c.exit : c.exitDim;
    ctx.setLineDash(hidden && squares ? [Math.max(2, v.scale / 10), Math.max(2, v.scale / 10)] : []);
    ctx.beginPath();
    const [k, ox, oy] = [v.scale, v.ox, v.oy];
    for (const e of lines) {
      if ((squares && s.exits.mark[e] === MARK_HIDDEN) !== hidden) continue;
      const a = s.exits.from[e];
      const b = s.exits.to[e];
      ctx.moveTo((s.x[a] - ox) * k, (s.y[a] - oy) * k);
      ctx.lineTo((s.x[b] - ox) * k, (s.y[b] - oy) * k);
    }
    ctx.stroke();
  }
  ctx.setLineDash([]);
  // A one-way exit: an arrow head at the room it leads to.
  if (squares && v.scale >= GLYPH_MIN) {
    ctx.fillStyle = c.exit;
    ctx.beginPath();
    for (const e of lines) {
      if (!s.exits.oneWay[e]) continue;
      const a = s.exits.from[e];
      const b = s.exits.to[e];
      const [x1, y1] = toScreen(v, s.x[a], s.y[a]);
      const [x2, y2] = toScreen(v, s.x[b], s.y[b]);
      const len = Math.hypot(x2 - x1, y2 - y1) || 1;
      const [ux, uy] = [(x2 - x1) / len, (y2 - y1) / len];
      const tip: [number, number] = [x2 - ux * half * 1.05, y2 - uy * half * 1.05];
      const w = Math.max(3, v.scale / 9);
      ctx.moveTo(tip[0], tip[1]);
      ctx.lineTo(tip[0] - ux * w * 1.6 + uy * w, tip[1] - uy * w * 1.6 - ux * w);
      ctx.lineTo(tip[0] - ux * w * 1.6 - uy * w, tip[1] - uy * w * 1.6 + ux * w);
      ctx.closePath();
    }
    ctx.fill();
  }
  ctx.restore();
}

/** The look of a room: base, spawning, visited or both, a boss lair. */
function look(s: SheetIndex, marks: SheetMarks, i: number): number {
  if (s.flags[i] & ROOM_BOSS) return 4;
  return (s.flags[i] & ROOM_SPAWNS ? 1 : 0) + (marks.visited[i] ? 2 : 0);
}

function drawRooms(ctx: Ctx, s: SheetIndex, v: SheetView, d: DrawInput, side: number, c: SheetColours) {
  const rooms = d.plan.rooms;
  const q = Math.max(1, side);
  // Small rooms have no outline, so they are filled lighter, as far as the outline's colour
  // when they are dots: the change is gradual, from 10 pixels a room down to 5.
  const t = d.plan.detail === "squares" ? Math.max(0, Math.min(1, (10 - side) / 5)) : 1;
  const base = blend(c.room, c.edge, t);
  const visited = blend(c.visited, blend(c.edge, c.hover, 0.35), t);
  const fills = [base, blend(c.spawn, c.lair, t * 0.5), visited, blend(c.spawn, visited, 0.5), c.spawn];
  // Each room's look once, then a path per look.
  const looks = new Uint8Array(rooms.length);
  const used = [false, false, false, false, false];
  for (let n = 0; n < rooms.length; n++) used[(looks[n] = look(s, d.marks, rooms[n]))] = true;
  const [sc, ox, oy, h] = [v.scale, v.ox, v.oy, q / 2];
  for (let k = 0; k < fills.length; k++) {
    if (!used[k]) continue;
    ctx.fillStyle = fills[k];
    ctx.beginPath();
    for (let n = 0; n < rooms.length; n++) {
      if (looks[n] !== k) continue;
      const i = rooms[n];
      ctx.rect((s.x[i] - ox) * sc - h, (s.y[i] - oy) * sc - h, q, q);
    }
    ctx.fill();
  }
  // Outlines once rooms are big enough to have them: a lair's red, a shop's blue.
  if (d.plan.detail !== "squares" || side < 7) {
    // Small: a boss lair is still a red dot that shows.
    ctx.fillStyle = c.lair;
    ctx.beginPath();
    let any = false;
    for (const i of rooms) {
      if (!(s.flags[i] & ROOM_BOSS)) continue;
      const [x, y] = toScreen(v, s.x[i], s.y[i]);
      const r = Math.max(1.5, q / 2);
      ctx.rect(x - r, y - r, r * 2, r * 2);
      any = true;
    }
    if (any) ctx.fill();
    return;
  }
  ctx.lineWidth = Math.max(1, Math.min(2, side / 14));
  for (const [colour, which] of [
    [c.edge, (i: number) => !(s.flags[i] & ROOM_BOSS) && !isShop(s.kind[i])],
    [c.shop, (i: number) => !(s.flags[i] & ROOM_BOSS) && isShop(s.kind[i])],
    [c.lair, (i: number) => !!(s.flags[i] & ROOM_BOSS)],
  ] as const) {
    ctx.strokeStyle = colour;
    ctx.beginPath();
    for (const i of rooms) {
      if (!which(i)) continue;
      const [x, y] = toScreen(v, s.x[i], s.y[i]);
      ctx.rect(x - side / 2, y - side / 2, side, side);
    }
    ctx.stroke();
  }
}

const isShop = (k: number) => k === KIND_SHOP || k === KIND_BANK || k === KIND_TRAINER;
const KIND_LETTER: Record<number, string> = { [KIND_SHOP]: "S", [KIND_TRAINER]: "T", [KIND_BANK]: "B", [KIND_ARENA]: "A" };

function drawGlyphs(ctx: Ctx, s: SheetIndex, v: SheetView, rooms: number[], side: number, c: SheetColours) {
  ctx.save();
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.font = `600 ${Math.round(side * 0.5)}px ${c.font}`;
  for (const i of rooms) {
    const [x, y] = toScreen(v, s.x[i], s.y[i]);
    if (s.flags[i] & ROOM_BOSS) {
      skull(ctx, x, y, side * 0.62, c.lair, c.background);
    } else if (KIND_LETTER[s.kind[i]]) {
      ctx.fillStyle = c.shop;
      ctx.fillText(KIND_LETTER[s.kind[i]], x, y + 0.5);
    }
    // Up and down: a small triangle in the corner.
    const vt = s.vertical[i];
    if (vt) {
      ctx.fillStyle = c.exit;
      const t = side * 0.16;
      ctx.beginPath();
      if (vt & 1) {
        const [cx, cy] = [x + side * 0.28, y - side * 0.26];
        ctx.moveTo(cx, cy - t / 2);
        ctx.lineTo(cx + t / 2, cy + t / 2);
        ctx.lineTo(cx - t / 2, cy + t / 2);
        ctx.closePath();
      }
      if (vt & 2) {
        const [cx, cy] = [x - side * 0.28, y + side * 0.26];
        ctx.moveTo(cx, cy + t / 2);
        ctx.lineTo(cx + t / 2, cy - t / 2);
        ctx.lineTo(cx - t / 2, cy - t / 2);
        ctx.closePath();
      }
      ctx.fill();
    }
  }
  ctx.restore();
}

/** A skull `size` across, centred on (x, y): a round head, a jaw and two eyes. */
export function skull(ctx: Ctx, x: number, y: number, size: number, fg: string, bg: string) {
  const r = size * 0.4;
  ctx.fillStyle = fg;
  ctx.beginPath();
  ctx.arc(x, y - size * 0.06, r, 0, Math.PI * 2);
  ctx.rect(x - r * 0.62, y + r * 0.35, r * 1.24, r * 0.7);
  ctx.fill();
  ctx.fillStyle = bg;
  ctx.beginPath();
  ctx.arc(x - r * 0.4, y - size * 0.04, r * 0.26, 0, Math.PI * 2);
  ctx.arc(x + r * 0.4, y - size * 0.04, r * 0.26, 0, Math.PI * 2);
  ctx.fill();
  ctx.beginPath();
  ctx.rect(x - r * 0.08, y + r * 0.5, r * 0.16, r * 0.55);
  ctx.fill();
}

function drawMarks(ctx: Ctx, sheet: number, v: SheetView, marks: ExitMark[], selected: ExitMark | null, c: SheetColours) {
  if (marks.length === 0) return;
  const r = Math.max(3, Math.min(7, v.scale / 7));
  ctx.save();
  ctx.lineWidth = Math.max(1.5, r / 2.5);
  for (const m of marks) {
    const [x, y] = toScreen(v, m.x, m.y);
    if (m.misfit) {
      // A stub out of the room: to another sheet a ring, bent within this one a dot.
      const other = m.toSheet !== sheet;
      ctx.strokeStyle = m.barred ? c.barred : c.mark;
      ctx.fillStyle = c.background;
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
      if (!other || m.mark !== MARK_NONE) {
        ctx.fillStyle = markColour(m, c);
        ctx.beginPath();
        ctx.arc(x, y, r * 0.45, 0, Math.PI * 2);
        ctx.fill();
      }
    } else {
      markGlyph(ctx, m, x, y, r, c);
    }
    if (m.barred) cross(ctx, x, y, r * 1.1, c.barred);
    if (selected && selected.from === m.from && selected.dir === m.dir && selected.misfit === m.misfit) {
      ctx.strokeStyle = c.hover;
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.arc(x, y, r * 1.8, 0, Math.PI * 2);
      ctx.stroke();
      ctx.lineWidth = Math.max(1.5, r / 2.5);
    }
  }
  ctx.restore();
}

function markColour(m: ExitMark, c: SheetColours): string {
  if (m.barred) return c.barred;
  switch (m.mark) {
    case MARK_LOCKED:
      return c.locked;
    case MARK_GATE:
      return c.gate;
    case MARK_DOOR:
      return c.door;
    default:
      return c.mark;
  }
}

/** A special exit's mark on its line: a bar across for a door (yellow when locked), a ring for
 * a hidden exit, a diamond for a phrase or command, a triangle for a gate. */
function markGlyph(ctx: Ctx, m: ExitMark, x: number, y: number, r: number, c: SheetColours) {
  const colour = markColour(m, c);
  ctx.strokeStyle = colour;
  ctx.fillStyle = colour;
  // Across the line: its direction turned a quarter.
  const horizontal = DIRS[m.dir] === "n" || DIRS[m.dir] === "s";
  switch (m.mark) {
    case MARK_DOOR:
    case MARK_LOCKED:
      ctx.fillRect(horizontal ? x - r : x - r * 0.35, horizontal ? y - r * 0.35 : y - r, horizontal ? r * 2 : r * 0.7, horizontal ? r * 0.7 : r * 2);
      break;
    case MARK_HIDDEN:
      ctx.fillStyle = c.background;
      ctx.beginPath();
      ctx.arc(x, y, r * 0.8, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
      break;
    case MARK_PHRASE:
      ctx.fillStyle = c.background;
      ctx.beginPath();
      ctx.moveTo(x, y - r);
      ctx.lineTo(x + r, y);
      ctx.lineTo(x, y + r);
      ctx.lineTo(x - r, y);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
      break;
    case MARK_GATE:
      ctx.beginPath();
      ctx.moveTo(x, y - r);
      ctx.lineTo(x + r, y + r * 0.8);
      ctx.lineTo(x - r, y + r * 0.8);
      ctx.closePath();
      ctx.fill();
      break;
    default:
      // A plain exit barred: the cross alone.
      break;
  }
}

function cross(ctx: Ctx, x: number, y: number, r: number, colour: string) {
  ctx.strokeStyle = colour;
  ctx.beginPath();
  ctx.moveTo(x - r, y - r);
  ctx.lineTo(x + r, y + r);
  ctx.moveTo(x + r, y - r);
  ctx.lineTo(x - r, y + r);
  ctx.stroke();
}

function drawLabels(ctx: Ctx, v: SheetView, p: DrawPlan, c: SheetColours) {
  if (p.labels.length === 0) return;
  ctx.save();
  ctx.font = `500 12px ${c.font}`;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.lineJoin = "round";
  ctx.lineWidth = 3;
  ctx.strokeStyle = c.background;
  ctx.fillStyle = c.label;
  for (const l of p.labels) {
    const [x, y] = toScreen(v, l.x, l.y);
    ctx.strokeText(l.name, x, y);
    ctx.fillText(l.name, x, y);
  }
  ctx.restore();
}

/** The route, the loop, the rooms the character may be in, the hover and the card's room, and
 * the character: drawn over everything, at every detail. */
function drawOverlays(ctx: Ctx, d: DrawInput, side: number, c: SheetColours) {
  const { sheet: s, view: v, marks } = d;
  const on = (i: number) => i >= 0 && s.level[i] === v.level;
  const w = Math.max(2, Math.min(5, v.scale / 9));
  ctx.save();
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  if (d.loop) path(ctx, s, v, d.loop.path, c.loop, w * 0.8, on);
  path(ctx, s, v, [marks.here, ...marks.route], c.route, w, on);
  if (d.loop && v.scale >= GLYPH_MIN / 2) stops(ctx, s, v, d.loop, side, c, on);
  const ring = (i: number, colour: string, grow: number, width: number) => {
    if (!on(i)) return;
    const [x, y] = toScreen(v, s.x[i], s.y[i]);
    const q = Math.max(6, side) + grow;
    ctx.strokeStyle = colour;
    ctx.lineWidth = width;
    ctx.strokeRect(x - q / 2, y - q / 2, q, q);
  };
  for (const i of marks.candidates) if (i !== marks.here) ring(i, c.candidate, 2, 1.5);
  if (d.hover !== undefined && d.hover >= 0) ring(d.hover, c.hover, 3, 1.5);
  if (d.selected !== undefined && d.selected >= 0) ring(d.selected, c.candidate, 4, 2.5);
  if (on(marks.here)) {
    const [x, y] = toScreen(v, s.x[marks.here], s.y[marks.here]);
    // Never smaller than a few pixels, so the character shows from far out.
    const q = Math.max(8, side);
    ctx.fillStyle = c.here;
    ctx.globalAlpha = 0.3;
    ctx.fillRect(x - q / 2 - 3, y - q / 2 - 3, q + 6, q + 6);
    ctx.globalAlpha = 1;
    ctx.fillRect(x - q / 2, y - q / 2, q, q);
  }
  ctx.restore();
}

function path(ctx: Ctx, s: SheetIndex, v: SheetView, rooms: number[], colour: string, width: number, on: (i: number) => boolean) {
  ctx.strokeStyle = colour;
  ctx.lineWidth = width;
  ctx.beginPath();
  let prev = -1;
  for (const i of rooms) {
    // A step off the level or the sheet breaks the line.
    if (on(i) && on(prev) && adjacent(s, prev, i)) {
      const [x1, y1] = toScreen(v, s.x[prev], s.y[prev]);
      const [x2, y2] = toScreen(v, s.x[i], s.y[i]);
      ctx.moveTo(x1, y1);
      ctx.lineTo(x2, y2);
    }
    prev = i;
  }
  ctx.stroke();
}

/** Two rooms a cell apart (a step that fits): only those are joined by a drawn path. */
function adjacent(s: SheetIndex, a: number, b: number): boolean {
  return Math.abs(s.x[a] - s.x[b]) <= 1 && Math.abs(s.y[a] - s.y[b]) <= 1;
}

function stops(ctx: Ctx, s: SheetIndex, v: SheetView, loop: SheetLoop, side: number, c: SheetColours, on: (i: number) => boolean) {
  const r = Math.max(5, Math.min(10, side * 0.28));
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.font = `700 ${Math.round(r * 1.3)}px ${c.font}`;
  loop.stops.forEach((i, n) => {
    if (!on(i)) return;
    const [x, y] = toScreen(v, s.x[i], s.y[i]);
    const [cx, cy] = [x + side / 2, y - side / 2];
    const skipped = loop.skip?.has(n);
    ctx.fillStyle = loop.at === n ? c.here : skipped ? c.exitDim : c.loop;
    ctx.beginPath();
    ctx.arc(cx, cy, r, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = c.background;
    ctx.fillText(String(n + 1), cx, cy + 0.5);
  });
}

/** `a` blended toward `b` by `t` (0 to 1), for `#rrggbb` colours (anything else: `a`, or `b`
 * past halfway). */
export function blend(a: string, b: string, t: number): string {
  const pa = /^#([0-9a-f]{6})$/i.exec(a.trim());
  const pb = /^#([0-9a-f]{6})$/i.exec(b.trim());
  if (!pa || !pb) return t > 0.5 ? b : a;
  const na = parseInt(pa[1], 16);
  const nb = parseInt(pb[1], 16);
  const k = Math.max(0, Math.min(1, t));
  const ch = (shift: number) => Math.round(((na >> shift) & 255) * (1 - k) + ((nb >> shift) & 255) * k);
  return `#${((ch(16) << 16) | (ch(8) << 8) | ch(0)).toString(16).padStart(6, "0")}`;
}

/** The size and scale of a level's picture: `PICTURE_SCALE` pixels a cell, less for a sheet too
 * wide for `PICTURE_MAX` pixels. */
export function pictureSize(s: SheetIndex): { scale: number; width: number; height: number; ox: number; oy: number } {
  const cw = s.maxX - s.minX + 3;
  const ch = s.maxY - s.minY + 3;
  const scale = Math.min(PICTURE_SCALE, PICTURE_MAX / cw, PICTURE_MAX / ch);
  return { scale, width: Math.max(1, Math.ceil(cw * scale)), height: Math.max(1, Math.ceil(ch * scale)), ox: s.minX - 1.5, oy: s.minY - 1.5 };
}

/** Draw a level of a sheet to a picture's canvas (as `pictureSize` sizes it): every room a dot,
 * every exit a hair line, the boss lairs red. */
export function drawPicture(ctx: Ctx, s: SheetIndex, level: number, c: SheetColours) {
  const size = pictureSize(s);
  const v: SheetView = { scale: size.scale, ox: size.ox, oy: size.oy, level };
  const q = Math.max(1, size.scale * ROOM_SIDE);
  ctx.globalAlpha = 0.55;
  ctx.strokeStyle = c.exitDim;
  ctx.lineWidth = Math.max(0.5, size.scale / 3);
  ctx.beginPath();
  for (let e = 0; e < s.exits.from.length; e++) {
    const a = s.exits.from[e];
    const b = s.exits.to[e];
    if (s.level[a] !== level || s.level[b] !== level || s.exits.dir[e] >= 8) continue;
    const [x1, y1] = toScreen(v, s.x[a], s.y[a]);
    const [x2, y2] = toScreen(v, s.x[b], s.y[b]);
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
  }
  ctx.stroke();
  ctx.globalAlpha = 1;
  for (const [colour, boss] of [
    [c.edge, false],
    [c.lair, true],
  ] as const) {
    ctx.fillStyle = colour;
    ctx.beginPath();
    for (let i = 0; i < s.n; i++) {
      if (s.level[i] !== level || !!(s.flags[i] & ROOM_BOSS) !== boss) continue;
      const [x, y] = toScreen(v, s.x[i], s.y[i]);
      ctx.rect(x - q / 2, y - q / 2, q, q);
    }
    ctx.fill();
  }
}
