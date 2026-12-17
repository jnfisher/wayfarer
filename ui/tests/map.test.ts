import { describe, expect, it } from "vitest";
import { CLASSIC_MAP } from "../src/lib/theme";
import {
  agoText,
  carryPan,
  clampRadius,
  describeRoom,
  drawMap,
  insertStops,
  loopText,
  minutesText,
  stopTip,
  MAP_RADIUS,
  MAX_MAP_RADIUS,
  metrics,
  roomAt,
  roomBox,
  roomCentre,
  walkBar,
  loopBar,
  walkText,
  zoomAt,
  ZOOMS,
  type Ctx,
  type MapView,
  type ViewState,
} from "../src/lib/map";
import type { MapRoom } from "../src/proto";

/** A 2D context that records what is drawn: rectangles, lines and text with their styles. */
class FakeCtx implements Ctx {
  fillStyle: Ctx["fillStyle"] = "";
  strokeStyle: Ctx["strokeStyle"] = "";
  lineWidth = 1;
  font = "";
  textAlign: CanvasTextAlign = "start";
  textBaseline: CanvasTextBaseline = "alphabetic";
  dash: number[] = [];
  at: [number, number] = [0, 0];
  calls: { op: string; args: number[]; style: string; dash: boolean; text?: string }[] = [];

  private rec(op: string, args: number[], style: string, text?: string) {
    this.calls.push({ op, args, style, dash: this.dash.length > 0, text });
  }
  setLineDash(d: number[]) {
    this.dash = d;
  }
  beginPath() {}
  moveTo(x: number, y: number) {
    this.at = [x, y];
  }
  lineTo(x: number, y: number) {
    this.rec("line", [...this.at, x, y], String(this.strokeStyle));
    this.at = [x, y];
  }
  closePath() {}
  stroke() {}
  fill() {
    this.rec("fill", [], String(this.fillStyle));
  }
  fillRect(x: number, y: number, w: number, h: number) {
    this.rec("fillRect", [x, y, w, h], String(this.fillStyle));
  }
  strokeRect(x: number, y: number, w: number, h: number) {
    this.rec("strokeRect", [x, y, w, h], String(this.strokeStyle));
  }
  fillText(text: string, x: number, y: number) {
    this.rec("text", [x, y], String(this.fillStyle), text);
  }
  texts() {
    return this.calls.filter((c) => c.op === "text").map((c) => c.text);
  }
}

const room = (n: number, x: number, y: number, extra: Partial<MapRoom> = {}): MapRoom => ({
  map: 1,
  room: n,
  name: `Room ${n}`,
  x,
  y,
  level: 0,
  spawns: false,
  visited: false,
  candidate: false,
  collides: false,
  ...extra,
});
const k = (n: number) => ({ map: 1, room: n });

// 10 (here) - e - 11 - door e - 12 ; 10 - n - 13 (shop, spawns) ; 11 - u - 14 (level 1) ;
// 12 -> one-way s -> 15 ; 15 collides with nothing but 16 collides at 13's cell.
const VIEW: MapView = {
  type: "map_view",
  session: "aria",
  center: k(10),
  level: 0,
  rooms: [
    room(10, 0, 0, { visited: true, candidate: true }),
    room(11, 1, 0, { visited: true }),
    room(12, 2, 0, { candidate: true }),
    room(13, 0, -1, { kind: "shop", spawns: true }),
    room(14, 1, 0, { level: 1 }),
    room(15, 2, 1),
    room(16, 0, -1, { collides: true }),
  ],
  exits: [
    { from: k(10), to: k(11), dir: "e", kind: "plain", one_way: false },
    { from: k(11), to: k(12), dir: "e", kind: "door", one_way: false },
    { from: k(10), to: k(13), dir: "n", kind: "hidden", one_way: false },
    { from: k(11), to: k(14), dir: "u", kind: "plain", one_way: false },
    { from: k(12), to: k(15), dir: "s", kind: "plain", one_way: true },
    { from: k(13), to: k(16), dir: "w", kind: "plain", one_way: false },
  ],
};

const vs = (over: Partial<ViewState> = {}): ViewState => ({
  width: 400,
  height: 300,
  zoom: 2,
  panX: 0,
  panY: 0,
  level: 0,
  ...over,
});

describe("radius", () => {
  it("is 15 by default and never more than 30", () => {
    expect(clampRadius(undefined)).toBe(MAP_RADIUS);
    expect(clampRadius(Number.NaN)).toBe(MAP_RADIUS);
    expect(clampRadius(99)).toBe(MAX_MAP_RADIUS);
    expect(clampRadius(0)).toBe(1);
    expect(clampRadius(7.4)).toBe(7);
  });
});

describe("drawing a map_view", () => {
  const ctx = new FakeCtx();
  drawMap(ctx, VIEW, vs(), "VGA");
  const m = metrics(2);

  it("clears to black and uses the VGA font at 16 px", () => {
    expect(ctx.calls[0]).toMatchObject({ op: "fillRect", args: [0, 0, 400, 300], style: CLASSIC_MAP.background });
    expect(ctx.font).toBe("16px VGA");
  });

  it("draws each room of the level as a 3x2-cell box at its (x, y)", () => {
    expect(m).toMatchObject({ boxW: 24, boxH: 32, pitchX: 40, pitchY: 48 });
    const fills = ctx.calls.filter((c) => c.op === "fillRect").slice(1);
    // 10, 11, 12, 13, 15: not 14 (level 1) nor 16 (collided, no fill).
    expect(fills.map((c) => c.args)).toEqual([
      [188, 134, 24, 32],
      [228, 134, 24, 32],
      [268, 134, 24, 32],
      [188, 86, 24, 32],
      [268, 182, 24, 32],
    ]);
    expect(fills[3].style).toBe(CLASSIC_MAP.spawn);
    expect(fills[0].style).toBe(CLASSIC_MAP.room);
  });

  it("frames the believed room white and doubled, candidates yellow, visited brighter", () => {
    const frames = ctx.calls.filter((c) => c.op === "strokeRect");
    const at = (x: number, y: number) => frames.filter((c) => c.args[0] < x + 8 && c.args[0] >= x && c.args[1] >= y && c.args[1] < y + 8);
    expect(at(188, 134).map((c) => c.style)).toEqual([CLASSIC_MAP.here, CLASSIC_MAP.here]);
    expect(at(268, 134).map((c) => c.style)).toEqual([CLASSIC_MAP.loop]);
    expect(at(228, 134).map((c) => c.style)).toEqual([CLASSIC_MAP.exit]);
    expect(at(268, 182).map((c) => c.style)).toEqual([CLASSIC_MAP.exitDim]);
  });

  it("draws a collided room as a dashed frame and none of its exits", () => {
    const dashed = ctx.calls.filter((c) => c.op === "strokeRect" && c.dash);
    expect(dashed).toHaveLength(1);
    expect(dashed[0].args[0]).toBeGreaterThan(188);
    // 13-16 (w) is not drawn: the lines are 10-11, 11-12 (two halves), 10-13, 12-15 and the
    // arrow head's two sides.
    const lines = ctx.calls.filter((c) => c.op === "line");
    expect(lines.filter((c) => c.args[0] < 188 || c.args[2] < 188)).toEqual([]);
  });

  it("draws exits by kind: solid, a door's gap and +, hidden dotted, one-way with a head", () => {
    const lines = ctx.calls.filter((c) => c.op === "line");
    // 10 e 11: from 10's east edge to 11's west edge, solid.
    expect(lines).toContainEqual(expect.objectContaining({ args: [212, 150, 228, 150], dash: false }));
    // 11 e 12, a door: two halves around x = 260 and a +.
    expect(lines.filter((c) => c.args[1] === 150 && c.args[0] >= 252 && c.args[2] <= 268).map((c) => c.args)).toEqual([
      [252, 150, 256, 150],
      [264, 150, 268, 150],
    ]);
    expect(ctx.calls).toContainEqual(expect.objectContaining({ op: "text", text: "+", args: [260, 150] }));
    // 10 n 13: hidden, dotted, from 10's top to 13's bottom.
    expect(lines).toContainEqual(expect.objectContaining({ args: [200, 134, 200, 118], dash: true }));
    // 12 s 15: one way, an arrow head filled at 15's top.
    expect(lines).toContainEqual(expect.objectContaining({ args: [280, 166, 280, 182] }));
    expect(ctx.calls.filter((c) => c.op === "fill")).toHaveLength(1);
  });

  it("marks up and down exits, kinds by letter", () => {
    expect(ctx.texts()).toEqual(expect.arrayContaining(["▲", "S", "+"]));
    const up = ctx.calls.find((c) => c.text === "▲")!;
    expect(up.args).toEqual([232, 142]); // 11's first cell, top row
    expect(ctx.texts()).not.toContain("▼");
  });

  it("shows the other level with a ▼ where the stairs come up", () => {
    const c = new FakeCtx();
    drawMap(c, VIEW, vs({ level: 1 }), "VGA");
    expect(c.texts()).toEqual(["▼"]);
  });

  it("draws the route as a path with step numbers", () => {
    const c = new FakeCtx();
    drawMap(c, { ...VIEW, route: [k(10), k(11), k(12)] }, vs(), "VGA");
    const route = c.calls.filter((x) => x.op === "line" && x.style === CLASSIC_MAP.route);
    expect(route.map((x) => x.args)).toEqual([
      [200, 150, 240, 150],
      [240, 150, 280, 150],
    ]);
    expect(c.calls.filter((x) => x.op === "text" && x.style === CLASSIC_MAP.route).map((x) => x.text)).toEqual(["1", "2"]);
  });

  it("draws a loop in yellow with its stops numbered, under the route", () => {
    const c = new FakeCtx();
    const loop = { path: [k(11), k(12), k(11)], stops: [k(11), k(12)] };
    drawMap(c, { ...VIEW, route: [k(10), k(11)] }, vs({ loop }), "VGA");
    const lines = c.calls.filter((x) => x.op === "line" && x.style === CLASSIC_MAP.loop);
    expect(lines.map((x) => x.args)).toEqual([
      [240, 150, 280, 150],
      [280, 150, 240, 150],
    ]);
    const first = c.calls.findIndex((x) => x.op === "line" && x.style === CLASSIC_MAP.loop);
    const route = c.calls.findIndex((x) => x.op === "line" && x.style === CLASSIC_MAP.route);
    expect(first).toBeLessThan(route);
    // 11 is the route's step 1, so it keeps that number; 12 shows its stop.
    const digits = (style: string) =>
      c.calls.filter((x) => x.op === "text" && x.style === style && /^\d+$/.test(x.text ?? "")).map((x) => x.text);
    expect(digits(CLASSIC_MAP.route)).toEqual(["1"]);
    expect(digits(CLASSIC_MAP.loop)).toEqual(["2"]);
  });
});

describe("hover and zoom", () => {
  it("finds the room under the pointer, a placed one before one that collided", () => {
    expect(roomAt(VIEW, vs(), 200, 150)?.room).toBe(10);
    expect(roomAt(VIEW, vs(), 200, 100)?.room).toBe(13);
    expect(roomAt(VIEW, vs(), 220, 150)).toBeNull(); // between boxes
    expect(roomAt(VIEW, vs({ level: 1 }), 240, 150)?.room).toBe(14);
    expect(roomAt(VIEW, vs({ panX: 40 }), 240, 150)?.room).toBe(10);
  });

  it("describes a room: name, map:room, spawns, exits, the belief", () => {
    expect(describeRoom(VIEW, VIEW.rooms[1])).toEqual([
      "Room 11",
      "1:11",
      "no spawns",
      "exits: w, e (door), u",
      "visited",
    ]);
    expect(describeRoom(VIEW, VIEW.rooms[3])).toEqual([
      "Room 13",
      "1:13 shop",
      "monsters spawn here",
      "exits: s (hidden), w",
    ]);
    expect(describeRoom(VIEW, VIEW.rooms[0]).at(-1)).toBe("believed here, visited");
  });

  it("has three cell sizes and zooms about the pointer", () => {
    expect(ZOOMS).toHaveLength(3);
    expect([0, 1, 2].map((z) => metrics(z).font)).toEqual([8, 12, 16]);
    const v = vs();
    // Out, at room 11's centre: 11 stays under the pointer.
    const out = zoomAt(v, -1, 240, 150);
    expect(out.zoom).toBe(1);
    expect(roomCentre(VIEW.rooms[1], { ...v, ...out })).toEqual([240, 150]);
    // Already at the largest: nothing changes.
    expect(zoomAt(v, 1, 0, 0)).toEqual({ zoom: 2, panX: 0, panY: 0 });
    expect(roomBox(VIEW.rooms[0], { ...v, zoom: 0 })).toEqual([194, 142, 12, 16]);
  });

  it("keeps a panned view still when the centre moves", () => {
    // The character moved east to 11: the new view is laid out around it.
    const next: MapView = { ...VIEW, center: k(11), rooms: VIEW.rooms.map((r) => ({ ...r, x: r.x - 1 })) };
    const v = vs({ panX: 15, panY: -5 });
    const pan = carryPan(VIEW, next, v);
    expect(roomCentre(next.rooms[2], { ...v, ...pan })).toEqual(roomCentre(VIEW.rooms[2], v));
    expect(carryPan(VIEW, { ...next, rooms: [] }, v)).toEqual({ panX: 15, panY: -5 });
  });
});

describe("the loops list", () => {
  it("says a loop's size", () => {
    const stop = { map: 1, room: 11, name: "Arena", monsters: [], arena: true, lair: false, regen: 0, bosses: [] };
    const l = { id: "1:10:8:doors:0", name: "Town", stops: [stop], path: [k(11)], steps: 0, doors: 0 };
    expect(loopText(l)).toBe("1 stop, 0 steps");
    expect(loopText({ ...l, stops: [stop, stop, stop], steps: 4, doors: 1 })).toBe("3 stops, 4 steps, 1 door");
  });
});

describe("the route bar", () => {
  it("lists the walker's commands still to type", () => {
    const walking = { to: k(15), name: "Small Pier", steps_left: 3, step: 2, commands: ["n", "e", "borrow skiff"] };
    expect(walkText(walking)).toBe("n, e, borrow skiff");
    expect(walkText(undefined)).toBe("");
    // From a brain that did not send them.
    expect(walkText({ ...walking, commands: undefined } as never)).toBe("");
  });
});

describe("the walk bar (C-087)", () => {
  const leg = { to: k(15), name: "Small Pier", steps_left: 3, step: 2, commands: ["n", "e", "borrow skiff"] };
  const bot = (over: object = {}) =>
    ({ state: "running", mode: "fight", narration: "Fight: giant rat", journey: { name: "Small Pier", to: k(15) }, ...over }) as never;
  it("is the leg on now", () => {
    expect(walkBar(leg, undefined, undefined)).toEqual({ name: "Small Pier", walking: leg });
  });
  it("keeps the last leg between legs of a Go to, saying what the bot does", () => {
    expect(walkBar(undefined, bot(), leg)).toEqual({ name: "Small Pier", walking: leg, paused: "Fight: giant rat" });
    // Before the first leg: the journey's name.
    expect(walkBar(undefined, bot({ narration: "" }), undefined)).toEqual({
      name: "Small Pier",
      walking: undefined,
      paused: "planning the next leg",
    });
  });
  it("is nothing without a Go to, or with the bot stopped", () => {
    expect(walkBar(undefined, undefined, leg)).toBeUndefined();
    expect(walkBar(undefined, bot({ journey: undefined }), leg)).toBeUndefined();
    expect(walkBar(undefined, bot({ state: "stopped" }), leg)).toBeUndefined();
  });
});

describe("a loop stop's tooltip", () => {
  const stop = {
    map: 1,
    room: 1865,
    name: "Large Wooden Room",
    monsters: ["minotaur chieftain"],
    arena: false,
    lair: true,
    regen: 0,
    bosses: [] as { name: string; regen_hours: number; up_in_minutes?: number }[],
  };

  it("says how long ago a time was", () => {
    const now = Date.parse("2026-10-22T12:00:00Z");
    expect(agoText("2026-10-22T11:59:40Z", now)).toBe("just now");
    expect(agoText("2026-10-22T11:55:00Z", now)).toBe("5 m ago");
    expect(agoText("2026-10-22T09:50:00Z", now)).toBe("2 h 10 m ago");
    expect(agoText("2026-10-19T12:00:00Z", now)).toBe("3 d ago");
  });

  it("says how long minutes are", () => {
    expect(minutesText(45)).toBe("45 m");
    expect(minutesText(60)).toBe("1 h");
    expect(minutesText(80)).toBe("1 h 20 m");
    expect(minutesText(1440)).toBe("24 h");
  });

  it("names what spawns and when it is back", () => {
    expect(stopTip(stop)).toBe("minotaur chieftain; lair, back 5 m after a kill");
  });

  it("says whether a boss should be up", () => {
    const up = { ...stop, bosses: [{ name: "minotaur chieftain", regen_hours: 24 }] };
    expect(stopTip(up)).toBe("minotaur chieftain; lair, back 5 m after a kill; minotaur chieftain should be up");
    const down = { ...stop, bosses: [{ name: "minotaur chieftain", regen_hours: 24, up_in_minutes: 80 }] };
    expect(stopTip(down)).toContain("minotaur chieftain should be up in 1 h 20 m");
  });

  it("copes with a brain that sends no bosses", () => {
    const { bosses: _bosses, ...old } = stop;
    expect(stopTip(old as unknown as typeof stop)).toBe("minotaur chieftain; lair, back 5 m after a kill");
  });
});

describe("making a loop from another", () => {
  const base = [k(1), k(2), k(3)];
  const room = (n: number, after: number | null) => ({ map: 9, room: n, name: `Room ${n}`, after });
  const at = (...rooms: number[]) => rooms.map((r) => (r < 100 ? k(r) : { map: 9, room: r }));

  it("keeps the loop as it was when nothing is added", () => {
    expect(insertStops(base, [])).toEqual(base);
  });

  it("puts a room in after the stop it names, first, or last", () => {
    expect(insertStops(base, [room(870, 2)])).toEqual(at(1, 2, 870, 3));
    expect(insertStops(base, [room(870, 0)])).toEqual(at(870, 1, 2, 3));
    expect(insertStops(base, [room(870, null)])).toEqual(at(1, 2, 3, 870));
    expect(insertStops(base, [room(870, 99)])).toEqual(at(1, 2, 3, 870));
  });

  it("counts in the loop as listed, so adding one does not shift another", () => {
    expect(insertStops(base, [room(870, 1), room(871, 1), room(872, 3)])).toEqual(at(1, 870, 871, 2, 3, 872));
  });
});

describe("the loop bar (C-092)", () => {
  const task = { loop_id: "1:10:8:doors:0", loop_name: "Gate", stop: 1, stops: [k(11), k(12), k(13)], skip: [] };
  const bot = (over: object = {}) => ({ state: "running", mode: "task", narration: "", task, ...over }) as never;
  const names = (key: { room: number }) => (key.room === 12 ? "Lair" : undefined);
  it("says the stop the loop is at or walking to, its name, and the leg", () => {
    const leg = { to: k(12), name: "Lair", steps_left: 1, step: 1, commands: ["n"] };
    expect(loopBar(bot(), leg, names)).toEqual({ name: "Loop Gate", progress: "stop 2/3", stop: "Lair", walking: leg });
    expect(loopBar(bot(), undefined, names)?.walking).toBeUndefined();
  });
  it("is nothing without a loop, with the bot stopped, or during a Go to", () => {
    expect(loopBar(bot({ task: undefined }), undefined, names)).toBeUndefined();
    expect(loopBar(bot({ state: "stopped" }), undefined, names)).toBeUndefined();
    expect(loopBar(bot({ journey: { name: "Road", to: k(11) } }), undefined, names)).toBeUndefined();
  });
});
