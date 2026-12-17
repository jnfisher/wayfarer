import { describe, expect, it } from "vitest";
import {
  barredSet,
  centreOn,
  DOWN,
  fitScale,
  indexOf,
  indexSheet,
  labels,
  MARK_DOOR,
  MARK_HIDDEN,
  MARK_LOCKED,
  MARK_MIN,
  markAtPoint,
  MAX_DOTS,
  MAX_LABELS,
  MAX_LINES,
  MAX_MARKS,
  MAX_SCALE,
  MAX_SQUARES,
  MIN_SCALE,
  nearestStep,
  plan,
  roomAtPoint,
  roomsInView,
  sheetMarks,
  stepFrom,
  stepLevel,
  STEPS,
  toScreen,
  toWorld,
  UP,
  visitedMask,
  wheelFactor,
  zoomBy,
  zoomTo,
  type SheetIndex,
  type SheetView,
} from "../src/lib/sheet";
import { blend, drawPicture, drawSheet, PLAIN_COLOURS, pictureSize } from "../src/lib/sheet-draw";
import type { MapSheet } from "../src/proto";

const W = 1200;
const H = 800;

/**
 * A made sheet: a 100 × 100 grid on level 0 (10,000 rooms), 50 × 50 on levels 1 and -1
 * (2,500 each): 15,000 rooms. Each room has an exit east and south; every seventh a door, every
 * eleventh locked, every thirteenth hidden; rooms on a 10-cell lattice go up and down; every
 * 97th room has a misfit east to another sheet (and its east exit is not listed).
 */
function madeSheet(): MapSheet {
  const rooms: MapSheet["rooms"] = [];
  const exits: MapSheet["exits"] = [];
  const misfits: MapSheet["misfits"] = [];
  const at = new Map<string, number>();
  const add = (x: number, y: number, level: number) => {
    const i = rooms.length;
    rooms.push([1, 1000 + i, x, y, level, i % 50 === 0 ? 1 : 0, i % 61 === 0 ? 3 : i % 5 === 0 ? 1 : 0]);
    at.set(`${x},${y},${level}`, i);
  };
  for (let y = 0; y < 100; y++) for (let x = 0; x < 100; x++) add(x, y, 0);
  for (const level of [1, -1]) for (let y = 0; y < 50; y++) for (let x = 0; x < 50; x++) add(x, y, level);
  for (let i = 0; i < rooms.length; i++) {
    const [, , x, y, level] = rooms[i];
    const east = at.get(`${x + 1},${y},${level}`);
    const south = at.get(`${x},${y + 1},${level}`);
    const mark = i % 13 === 0 ? MARK_HIDDEN : i % 11 === 0 ? MARK_LOCKED : i % 7 === 0 ? MARK_DOOR : 0;
    if (i % 97 === 0) misfits.push([i, 2, 9, 9000 + i, 7, 0, 0]);
    else if (east !== undefined) exits.push([i, east, 2, 0, mark, 0]);
    if (south !== undefined) exits.push([i, south, 1, 0, 0, i % 17 === 0 ? 1 : 0]);
    const up = at.get(`${x},${y},${level + 1}`);
    if (up !== undefined && x % 10 === 0 && y % 10 === 0) exits.push([i, up, UP, 0, i % 20 === 0 ? MARK_DOOR : 0, 0]);
  }
  const areas: MapSheet["areas"] = [];
  for (let ay = 0; ay < 100; ay += 20)
    for (let ax = 0; ax < 100; ax += 20)
      areas.push({ name: `Area ${ax}-${ay}`, level: 0, rooms: 400, x10: (ax + 10) * 10, y10: (ay + 10) * 10 });
  areas.push({ name: "Upstairs", level: 1, rooms: 2500, x10: 250, y10: 250 });
  return {
    session: "aria",
    sheet: 1,
    name: "Made",
    min_x: 0,
    min_y: 0,
    max_x: 99,
    max_y: 99,
    min_level: -1,
    max_level: 1,
    rooms,
    exits,
    misfits,
    areas,
  };
}

const s: SheetIndex = indexSheet(madeSheet());
const view = (scale: number, cx: number, cy: number, level = 0): SheetView =>
  centreOn({ scale, ox: 0, oy: 0, level }, cx, cy, W, H);
/** Scales from far beyond the sheet to the closest, geometrically. */
const SCALES = Array.from({ length: 40 }, (_, i) => MIN_SCALE * Math.pow(MAX_SCALE / MIN_SCALE, i / 39));

describe("the sheet", () => {
  it("indexes every room, its cell and its exits", () => {
    expect(s.n).toBe(15000);
    expect(s.levels).toEqual([-1, 0, 1]);
    expect(indexOf(s, { map: 1, room: 1000 })).toBe(0);
    expect(indexOf(s, { map: 1, room: 1 })).toBe(-1);
    // The room in the middle of level 0 has four exits touching it.
    const i = indexOf(s, { map: 1, room: 1000 + 50 * 100 + 51 });
    expect(s.adjStart[i + 1] - s.adjStart[i]).toBe(4);
    // On the lattice: up from level 0, and down from level 1.
    expect(s.vertical[0] & 1).toBe(1);
    expect(s.vertical[10000] & 2).toBe(2);
  });

  it("yields a bounded number of things to draw for any view", () => {
    const barred = barredSet({ barred: [[1, 1007, 2]] });
    for (const scale of SCALES) {
      for (const [cx, cy] of [
        [50, 50],
        [0, 0],
        [99, 99],
        [-500, 40],
        [25, 25],
      ]) {
        for (const level of [-1, 0, 1, 5]) {
          const p = plan(s, view(scale, cx, cy, level), W, H, barred);
          const cap = p.detail === "squares" ? MAX_SQUARES : p.detail === "dots" ? MAX_DOTS : 0;
          expect(p.rooms.length, `${p.detail} at ${scale}`).toBeLessThanOrEqual(cap);
          expect(p.faint.length).toBeLessThanOrEqual(MAX_DOTS * 2);
          expect(p.lines.length).toBeLessThanOrEqual(MAX_LINES);
          expect(p.marks.length).toBeLessThanOrEqual(MAX_MARKS);
          expect(p.labels.length).toBeLessThanOrEqual(MAX_LABELS);
          if (p.detail === "picture") expect(p.rooms.length + p.lines.length + p.marks.length).toBe(0);
        }
      }
    }
  });

  it("draws squares close, dots farther, then the picture, as it zooms out", () => {
    const at = (scale: number) => plan(s, view(scale, 50, 50), W, H).detail;
    expect(at(64)).toBe("squares");
    expect(at(18)).toBe("squares");
    // At 8 px a cell the whole level is in view: more rooms than squares are drawn for.
    expect(at(8)).toBe("dots");
    expect(at(1)).toBe("picture");
    // At 12 px a cell squares would be big enough, but 6,900 rooms are in view: dots.
    const busy = plan(s, view(12, 50, 50), W, H);
    expect(busy.rooms.length).toBeGreaterThan(MAX_SQUARES);
    expect(busy.detail).toBe("dots");
  });

  it("culls to the rooms in view", () => {
    const v = view(36, 50, 50);
    const rooms = roomsInView(s, v, W, H, 0);
    // 1200 / 36 ≈ 33 cells across and 22 down, a cell of slack each side.
    expect(rooms.length).toBeGreaterThan(33 * 22);
    expect(rooms.length).toBeLessThan(37 * 26);
    for (const i of rooms) {
      const [x, y] = toScreen(v, s.x[i], s.y[i]);
      expect(x).toBeGreaterThan(-36 * 1.5);
      expect(x).toBeLessThan(W + 36 * 1.5);
      expect(y).toBeGreaterThan(-36 * 1.5);
      expect(y).toBeLessThan(H + 36 * 1.5);
    }
  });

  it("keeps the point zoomed about still", () => {
    let v = view(20, 40, 40);
    for (const [factor, px, py] of [
      [1.7, 100, 200],
      [0.3, 900, 50],
      [wheelFactor(-120), 600, 400],
      [wheelFactor(240), 3, 797],
      [50, 10, 10],
      [0.001, 1100, 700],
    ]) {
      const before = toWorld(v, px, py);
      v = zoomBy(v, factor, px, py);
      const after = toWorld(v, px, py);
      expect(after[0]).toBeCloseTo(before[0], 9);
      expect(after[1]).toBeCloseTo(before[1], 9);
      expect(v.scale).toBeGreaterThanOrEqual(MIN_SCALE);
      expect(v.scale).toBeLessThanOrEqual(MAX_SCALE);
    }
    // A named step zooms to its scale about the middle, which stays still.
    const mid = toWorld(v, W / 2, H / 2);
    v = zoomTo(v, STEPS[1].scale, W / 2, H / 2);
    expect(toWorld(v, W / 2, H / 2)[0]).toBeCloseTo(mid[0], 9);
    expect(nearestStep(v.scale)).toBe("Room");
  });

  it("finds the room under a point at every detail level", () => {
    const target = indexOf(s, { map: 1, room: 1000 + 37 * 100 + 62 });
    const seen = new Set<string>();
    for (const scale of SCALES) {
      const v = view(scale, 50, 50);
      seen.add(plan(s, v, W, H).detail);
      const [px, py] = toScreen(v, s.x[target], s.y[target]);
      expect(roomAtPoint(s, v, px, py), `at ${scale}`).toBe(target);
      // A little off the centre, still inside its cell (or within 8 px when rooms are small).
      const off = Math.min(0.4 * scale, 3);
      expect(roomAtPoint(s, v, px + off, py - off)).toBe(target);
    }
    expect([...seen].sort()).toEqual(["dots", "picture", "squares"]);
    // Nothing where there is no room.
    const v = view(36, 150, 50);
    expect(roomAtPoint(s, v, W / 2, H / 2)).toBe(-1);
  });

  it("steps through the levels and shows the right rooms on each", () => {
    expect(stepLevel(s, 0, 1)).toBe(1);
    expect(stepLevel(s, 1, 1)).toBe(1);
    expect(stepLevel(s, 0, -1)).toBe(-1);
    expect(stepLevel(s, -1, -1)).toBe(-1);
    expect(stepLevel(s, 7, -1)).toBe(1);
    const at = (level: number) => plan(s, view(24, 20, 20, level), W, H);
    const up = at(stepLevel(s, 0, 1));
    expect(up.rooms.length).toBeGreaterThan(0);
    expect(up.rooms.every((i) => s.level[i] === 1)).toBe(true);
    // The level below shows faintly; none above, as there is none.
    expect(up.faint.length).toBeGreaterThan(0);
    expect(up.faint.every((i) => s.level[i] === 0)).toBe(true);
    const ground = at(0);
    expect(ground.rooms.every((i) => s.level[i] === 0)).toBe(true);
    expect(new Set(ground.faint.map((i) => s.level[i]))).toEqual(new Set([-1, 1]));
    // A line joins two rooms of the level shown; up and down are never lines.
    for (const e of [...up.lines, ...ground.lines]) {
      expect(s.exits.dir[e]).toBeLessThan(UP);
      expect(s.level[s.exits.from[e]]).toBe(s.level[s.exits.to[e]]);
    }
  });

  it("draws a misfit exit as a mark, never a line", () => {
    const from = 97 * 3; // a room with a misfit east
    const v = view(40, s.x[from], s.y[from]);
    const p = plan(s, v, W, H);
    const mark = p.marks.find((m) => m.misfit && m.from === from);
    expect(mark).toMatchObject({ dir: 2, toSheet: 7, to: { map: 9, room: 9000 + from } });
    // No line goes east from it.
    expect(p.lines.some((e) => s.exits.from[e] === from && s.exits.dir[e] === 2)).toBe(false);
    // Its mark sits on the room's east edge, and a click there finds it.
    const [px, py] = toScreen(v, mark!.x, mark!.y);
    expect(px).toBeGreaterThan(toScreen(v, s.x[from], s.y[from])[0]);
    expect(markAtPoint(p, v, px + 2, py - 1)).toBe(mark);
  });

  it("takes a click on a room's centre for the room, not its mark, at the marks' smallest zoom", () => {
    const door = 7 * 2; // 14: a door east
    const v = view(MARK_MIN, s.x[door], s.y[door]);
    const p = plan(s, v, W, H);
    const m = p.marks.find((k) => !k.misfit && k.from === door && k.dir === 2);
    expect(m).toBeTruthy();
    const [cx, cy] = toScreen(v, s.x[door], s.y[door]);
    expect(markAtPoint(p, v, cx, cy)).toBeNull();
    // A little off centre toward the mark is still the room.
    expect(markAtPoint(p, v, cx + 2, cy)).toBeNull();
    expect(roomAtPoint(s, v, cx, cy)).toBe(door);
    // On the mark, the mark.
    const [mx, my] = toScreen(v, m!.x, m!.y);
    expect(markAtPoint(p, v, mx + 1, my)).toBe(m);
  });

  it("marks special exits on their line, barred ones too, from the marks' zoom on", () => {
    const door = 7 * 2; // 14: a door east
    const v = view(40, s.x[door], s.y[door]);
    // Room 15's way west is the way back of 14's east: barred, it bars the line.
    const p = plan(s, v, W, H, barredSet({ barred: [[1, 1000 + 15, 3]] }));
    const m = p.marks.find((k) => !k.misfit && k.from === door && k.dir === 2);
    expect(m).toMatchObject({ mark: MARK_DOOR, barred: true, x: s.x[door] + 0.5, y: s.y[door] });
    const open = plan(s, v, W, H).marks.find((k) => !k.misfit && k.from === door && k.dir === 2);
    expect(open?.barred).toBe(false);
    const plain = p.marks.find((k) => !k.misfit && k.from === 16 && k.dir === 2);
    expect(plain).toBeUndefined();
    // Too far out for marks: none.
    expect(plan(s, view(MARK_MIN - 1, 50, 50), W, H).marks).toEqual([]);
  });

  it("marks a special exit up at the corner of whichever room is on the level", () => {
    // Room 0 goes up through a door (0 % 20 === 0) to level 1's first room.
    const below = plan(s, view(40, 0, 0, 0), W, H).marks.find((m) => m.dir === UP && m.from === 0);
    expect(below).toMatchObject({ mark: MARK_DOOR, to: { map: 1, room: 1000 + 10000 } });
    const above = plan(s, view(40, 0, 0, 1), W, H).marks.find((m) => m.from === 10000);
    expect(above).toMatchObject({ dir: DOWN, to: { map: 1, room: 1000 } });
  });

  it("names the areas far out, biggest first, none overlapping", () => {
    const v = view(4, 50, 50);
    const ls = labels(s, v, W, H);
    expect(ls.length).toBeGreaterThan(0);
    expect(ls.length).toBeLessThanOrEqual(MAX_LABELS);
    expect(ls.every((l) => l.name.startsWith("Area"))).toBe(true);
    expect(plan(s, view(36, 50, 50), W, H).labels).toEqual([]);
    expect(labels(s, view(4, 25, 25, 1), W, H).map((l) => l.name)).toEqual(["Upstairs"]);
  });

  it("puts the marks on the sheet's rooms", () => {
    const visited = visitedMask(s, { "1/1000": true, "1/1001": true, "9/9": true });
    expect(visited[0] + visited[1]).toBe(2);
    const m = sheetMarks(
      s,
      { at: { map: 1, room: 1002 }, route: [{ map: 1, room: 1002 }, { map: 9, room: 9 }, { map: 1, room: 1003 }], stops: [] },
      visited,
    );
    expect(m.here).toBe(2);
    expect(m.route).toEqual([2, -1, 3]);
  });

  it("zooms in steps and fits the sheet", () => {
    expect(stepFrom(20, 1)).toBe(36);
    expect(stepFrom(36, 1)).toBe(64);
    expect(stepFrom(36, -1)).toBe(18);
    expect(stepFrom(1, -1)).toBeCloseTo(1 / 1.6);
    expect(stepFrom(64, 1)).toBe(MAX_SCALE);
    const f = fitScale(s, W, H);
    expect(f * 102).toBeLessThanOrEqual(H + 1e-9);
    // Fitted, the level is the picture, and every room of it is still found by a click.
    const v = centreOn({ scale: f, ox: 0, oy: 0, level: 0 }, 49.5, 49.5, W, H);
    expect(plan(s, v, W, H).detail).not.toBe("squares");
  });

  it("draws rooms of a look in one pass, so a frame's calls do not grow with the rooms", () => {
    const counts: Record<string, number> = {};
    const ctx = new Proxy({} as Record<string | symbol, unknown>, {
      get: (t, k) => (k in t ? t[k] : (counts[String(k)] = 0, () => void (counts[String(k)] = (counts[String(k)] ?? 0) + 1))),
      set: (t, k, v) => ((t[k] = v), true),
    });
    const marks = sheetMarks(s, { at: { map: 1, room: 1000 + 5050 } }, undefined);
    for (const scale of [40, 18, 8, 3]) {
      for (const k of Object.keys(counts)) counts[k] = 0;
      const v = view(scale, 50, 50);
      const p = plan(s, v, W, H);
      const drawn = drawSheet(ctx as never, { sheet: s, view: v, width: W, height: H, plan: p, marks }, PLAIN_COLOURS);
      expect(drawn).toBe(p.rooms.length);
      // Fills and strokes are per look and per kind of line, not per room (glyphs and marks
      // aside, which are only drawn close in).
      if (scale < 16) {
        expect(counts.fill ?? 0).toBeLessThan(12);
        expect(counts.stroke ?? 0).toBeLessThan(12);
      }
    }
    // The picture is the level once, sized to the sheet.
    const size = pictureSize(s);
    expect(size.width).toBeLessThanOrEqual(4096);
    drawPicture(ctx as never, s, 0, PLAIN_COLOURS);
  });

  it("blends colours", () => {
    expect(blend("#000000", "#ffffff", 0.5)).toBe("#808080");
    expect(blend("#102030", "#102030", 0.3)).toBe("#102030");
    expect(blend("red", "#ffffff", 0.2)).toBe("red");
  });
});
