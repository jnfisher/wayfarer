import { describe, expect, it } from "vitest";
import {
  agoText,
  clampRadius,
  insertStops,
  loopText,
  minutesText,
  stopTip,
  MAP_RADIUS,
  MAX_MAP_RADIUS,
  walkBar,
  loopBar,
  walkText,
} from "../src/lib/map";

const k = (n: number) => ({ map: 1, room: n });

describe("radius", () => {
  it("is 15 by default and never more than 30", () => {
    expect(clampRadius(undefined)).toBe(MAP_RADIUS);
    expect(clampRadius(Number.NaN)).toBe(MAP_RADIUS);
    expect(clampRadius(99)).toBe(MAX_MAP_RADIUS);
    expect(clampRadius(0)).toBe(1);
    expect(clampRadius(7.4)).toBe(7);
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
