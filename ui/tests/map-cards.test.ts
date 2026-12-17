import { describe, expect, it } from "vitest";
import { bossLine, distanceLine, exitHas, exitTitle, kindLine, positionText, roomTip, trainerLine, wayWord } from "../src/lib/map-cards";
import { DEFAULT_PLACE, fitOver, fitPinned, loadMapPlace, MAP_PLACE_KEY, MIN_W, saveMapPlace } from "../src/lib/map-panel";
import type { MapExitCard, MapRoomCard } from "../src/proto";

const room: MapRoomCard = { session: "kas", map: 1, room: 5, name: "Ironworks", exits: [] };
const NOW = Date.parse("2026-12-17T12:00:00Z");

describe("the cards' words", () => {
  it("names ways in words, and a room command as typed", () => {
    expect(wayWord("ne")).toBe("northeast");
    expect(wayWord("u")).toBe("up");
    expect(wayWord("go vortex")).toBe("go vortex");
  });

  it("says what kind of room it is", () => {
    expect(kindLine(room)).toBeUndefined();
    expect(kindLine({ ...room, kind: "shop", shop: { name: "Smithy", kind: "shop" } })).toBe("Shop · Smithy");
    expect(kindLine({ ...room, name: "Bank of Godfrey", kind: "bank", shop: { name: "Bank of Godfrey", kind: "bank" } })).toBe("Bank");
    expect(kindLine({ ...room, bosses: [{ name: "chieftain" }] })).toBe("Boss lair");
    expect(trainerLine({ ...room, shop: { name: "Guild", kind: "trainer", levels: "2 to 10", class: "Warrior" } })).toBe("levels 2 to 10, Warriors");
  });

  it("says how far, or why there is no way", () => {
    expect(distanceLine({ ...room, steps: 1 }, "Kasimir", false)).toBe("1 room from Kasimir");
    expect(distanceLine({ ...room, steps: 4 }, "Kasimir", false)).toBe("4 rooms from Kasimir");
    expect(distanceLine(room, "Kasimir", true)).toBe("Kasimir is here");
    expect(distanceLine({ ...room, no_route: true, why: "level 30 needed" }, "Kasimir", false)).toBe("No route: level 30 needed");
  });

  it("says when a boss last fell and when it should be up", () => {
    const at = "2026-12-17T11:00:00Z";
    expect(bossLine({ name: "b", regen_hours: 2, last_killed: at, up_in_minutes: 60 }, "Kasimir", NOW)).toBe(
      "last fell to Kasimir 1 h ago · up in 1 h",
    );
    expect(bossLine({ name: "b", regen_hours: 1, last_killed: at }, "Kasimir", NOW)).toBe("last fell to Kasimir 1 h ago · should be up");
    expect(bossLine({ name: "b", last_killed: at }, "Kasimir", NOW)).toBe("last fell to Kasimir 1 h ago · back time not known");
    expect(bossLine({ name: "b" }, "Kasimir", NOW)).toBe("never killed by Kasimir · should be up");
  });

  it("titles an exit and says whether the character has what it needs", () => {
    const card: MapExitCard = { session: "kas", map: 1, room: 5, dir: "s", to: { map: 1, room: 6 }, kind: "a locked gate", mark: 2, passes: true, does: "" };
    expect(exitTitle(card)).toBe("Locked gate, south");
    expect(exitHas(card, "Kasimir")).toBeUndefined();
    expect(exitHas({ ...card, needs: "level 30" }, "Kasimir")).toEqual({ text: "Not known yet whether Kasimir has it", tone: "dim" });
    expect(exitHas({ ...card, needs: "level 30", meets: false, has: "level 12" }, "Kasimir")).toEqual({
      text: "Kasimir does not have it (level 12)",
      tone: "bad",
    });
  });
});

describe("the room numbers (C-176 row #73)", () => {
  it("names the believed room, with how many it may be while unsure", () => {
    expect(positionText({ map: 1, room: 2140, candidates: 1 })).toBe("1:2140");
    expect(positionText({ map: 1, room: 2140, candidates: 3 })).toBe("1:2140 (1 of 3)");
    expect(positionText({ candidates: 0 })).toBe("unknown");
    expect(positionText(undefined)).toBe("unknown");
  });

  it("puts a room's map:room in its tip, after a lair's bosses", () => {
    expect(roomTip(1, 11, false)).toBe("1:11");
    expect(roomTip(1, 11, true)).toBe("☠ a boss lair · 1:11");
    expect(roomTip(1, 11, true, ["fire giant", "ogre"])).toBe("☠ fire giant, ogre · 1:11");
  });
});

describe("where the panel sits", () => {
  const store = () => {
    const m = new Map<string, string>();
    return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), m };
  };

  it("keeps the mode and the sizes in the browser, and falls back on anything broken", () => {
    const s = store();
    expect(loadMapPlace(s)).toEqual(DEFAULT_PLACE);
    saveMapPlace(s, { mode: "pinned", over: { x: 5, y: 6, w: 700, h: 500 }, pinnedW: 480 });
    expect(loadMapPlace(s)).toEqual({ mode: "pinned", over: { x: 5, y: 6, w: 700, h: 500 }, pinnedW: 480 });
    s.m.set(MAP_PLACE_KEY, "{not json");
    expect(loadMapPlace(s)).toEqual(DEFAULT_PLACE);
    s.m.set(MAP_PLACE_KEY, JSON.stringify({ mode: "sideways", over: { w: 10 } }));
    expect(loadMapPlace(s)).toMatchObject({ mode: "over", over: { w: MIN_W } });
  });

  it("keeps the popped-over box inside the view, and the pinned width to two thirds", () => {
    expect(fitOver({ x: 900, y: 700, w: 560, h: 520 }, 1200, 800)).toEqual({ x: 640, y: 280, w: 560, h: 520 });
    expect(fitOver({ x: 0, y: 0, w: 2000, h: 2000 }, 1200, 800)).toEqual({ x: 0, y: 0, w: 1200, h: 800 });
    expect(fitPinned(1000, 1200)).toBe(800);
    expect(fitPinned(100, 1200)).toBe(MIN_W);
  });
});
