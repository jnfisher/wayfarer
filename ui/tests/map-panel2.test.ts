// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import MapPanel2 from "../src/map/MapPanel2.svelte";
import RoomCard from "../src/map/RoomCard.svelte";
import ExitCard from "../src/map/ExitCard.svelte";
import { indexSheet } from "../src/lib/sheet";
import type { CharacterState, MapExitCard, MapRoomCard, MapSheet } from "../src/proto";

const session = { id: "kas", name: "Kasimir", server: "silvermere", state: "realm", last_seq: 0 } as const;

const made: MapSheet = {
  session: "kas",
  sheet: 1,
  name: "Silvermere",
  min_x: 0,
  min_y: 0,
  max_x: 1,
  max_y: 0,
  min_level: 0,
  max_level: 0,
  rooms: [
    [1, 10, 0, 0, 0, 0, 0],
    [1, 11, 1, 0, 0, 5, 3],
  ],
  exits: [[0, 1, 2, 2, 2, 0]],
  misfits: [],
  areas: [],
};

const here: CharacterState = {
  position: { map: 1, room: 10, candidates: 1 },
  map: { sheet: 1, at: { map: 1, room: 10 }, sure: true },
};

beforeEach(() => {
  vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
});
afterEach(cleanup);

function mount(props: Record<string, unknown> = {}) {
  const calls = { onsheet: vi.fn(), onroomcard: vi.fn(), onexitcard: vi.fn(), onwalk: vi.fn(), onstop: vi.fn(), onclose: vi.fn(), onmode: vi.fn() };
  render(MapPanel2, {
    session,
    character: here,
    attached: true,
    mode: "over",
    sheets: {},
    roomCards: {},
    exitCards: {},
    ...calls,
    ...props,
  } as never);
  return calls;
}

describe("the new map panel", () => {
  it("asks for the character's sheet by the id in its marks, once it lacks it", () => {
    const c = mount();
    expect(c.onsheet).toHaveBeenCalledWith("kas", 1);
    expect(screen.getByText("Fetching the map from the brain…")).toBeTruthy();
  });

  it("asks for the character's own sheet when the marks name none, and says why there is none", () => {
    const c = mount({ character: { position: { map: 1, room: 10, candidates: 1 } } });
    expect(c.onsheet).toHaveBeenCalledWith("kas");
    cleanup();
    mount({ character: { position: { map: 1, room: 10, candidates: 1 } }, missing: "no world pack" });
    expect(screen.getByText("No world pack: the brain has no map.")).toBeTruthy();
  });

  it("asks nothing once the page has the sheet, and draws it", () => {
    const c = mount({ sheets: { 1: indexSheet(made) } });
    expect(c.onsheet).not.toHaveBeenCalled();
    expect(screen.getByLabelText("Map of Silvermere around Kasimir")).toBeTruthy();
    expect(screen.getByText("Silvermere, level 0")).toBeTruthy();
  });

  it("names the believed room's map:room in the header, with how many it may be while unsure", async () => {
    const props = { session, character: here, attached: true, mode: "over", sheets: { 1: indexSheet(made) }, roomCards: {}, exitCards: {}, onsheet: vi.fn(), onroomcard: vi.fn(), onexitcard: vi.fn(), onwalk: vi.fn(), onstop: vi.fn(), onclose: vi.fn(), onmode: vi.fn() };
    const { rerender } = render(MapPanel2, props as never);
    const room = screen.getByRole("status", { name: "Believed room" });
    expect(room.textContent).toBe("1:10");
    expect(room.classList.contains("unsure")).toBe(false);
    await rerender({ ...props, character: { ...here, position: { map: 1, room: 10, candidates: 3 } } } as never);
    expect(room.textContent).toBe("1:10 (1 of 3)");
    expect(room.classList.contains("unsure")).toBe(true);
  });

  it("shows today's drawing for a pack built before places, and says it needs rebuilding", () => {
    mount({ character: { position: { map: 1, room: 10, candidates: 1 } }, missing: "no places" });
    expect(screen.getByText(/built before rooms had fixed places/)).toBeTruthy();
    // Today's drawing says the room in its own corner; the header does not say it twice.
    expect(screen.queryByRole("status", { name: "Believed room" })).toBeNull();
    // Today's panel, without its fight tick: the walks here do not take it.
    expect(screen.getByLabelText("Go to")).toBeTruthy();
    expect(screen.queryByText("fight on the way")).toBeNull();
  });

  it("says so without a brain or a position", () => {
    mount({ attached: false });
    expect(screen.getByText(/No brain attached/)).toBeTruthy();
    cleanup();
    mount({ character: {} });
    expect(screen.getByText("position unknown: re-sync or look")).toBeTruthy();
  });

  it("has the go box and the loops, without today's fight tick", () => {
    mount({ sheets: { 1: indexSheet(made) } });
    expect(screen.getByLabelText("Go to")).toBeTruthy();
    expect(screen.getByLabelText("Find a loop")).toBeTruthy();
    expect(screen.queryByText("fight on the way")).toBeNull();
  });

  it("pins and pops over, and Esc or its button closes it", async () => {
    const c = mount({ sheets: { 1: indexSheet(made) } });
    await fireEvent.click(screen.getByRole("button", { name: "Pin" }));
    expect(c.onmode).toHaveBeenCalledWith("pinned");
    await fireEvent.keyDown(screen.getByRole("region", { name: "Map" }), { key: "Escape" });
    expect(c.onclose).toHaveBeenCalledTimes(1);
    await fireEvent.click(screen.getByRole("button", { name: "Esc" }));
    expect(c.onclose).toHaveBeenCalledTimes(2);
  });

  it("closes an open card when the sheet shown changes under it", async () => {
    const other: MapSheet = { ...made, sheet: 2, name: "Elsewhere", rooms: [[2, 20, 0, 0, 0, 0, 0]], exits: [] };
    const sheets = { 1: indexSheet(made), 2: indexSheet(other) };
    const fled = { at: new Date().toISOString(), kind: "flee", map: 1, room: 11, name: "" };
    const calls = { onsheet: vi.fn(), onroomcard: vi.fn(), onexitcard: vi.fn(), onwalk: vi.fn(), onstop: vi.fn(), onclose: vi.fn(), onmode: vi.fn() };
    const props = { session, character: { ...here, places: [fled] }, attached: true, mode: "over", sheets, roomCards: {}, exitCards: {}, ...calls };
    const { rerender } = render(MapPanel2, props as never);
    // The eye on a recent place opens its room's card.
    await fireEvent.click(screen.getByRole("button", { name: "Go list" }));
    await fireEvent.click(screen.getByRole("button", { name: /fled|flee/i }));
    await fireEvent.click(screen.getByRole("button", { name: "Show on the map" }));
    expect(screen.getByRole("dialog", { name: "Room 1:11" })).toBeTruthy();
    // The character walks onto another sheet: the card (indexed on the old one) closes.
    const moved = { position: { map: 2, room: 20, candidates: 1 }, map: { sheet: 2, at: { map: 2, room: 20 }, sure: true }, places: [fled] };
    await rerender({ ...props, character: moved } as never);
    expect(screen.getByText("Elsewhere, level 0")).toBeTruthy();
    expect(screen.queryByRole("dialog", { name: "Room 1:11" })).toBeNull();
  });

  it("steps the zoom by name and says which", async () => {
    mount({ sheets: { 1: indexSheet(made) } });
    expect(screen.getByRole("button", { name: "Room" }).getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByText(/Level 0/)).toBeTruthy();
  });
});

const lairCard: MapRoomCard = {
  session: "kas",
  map: 1,
  room: 11,
  name: "Large Wooden Room",
  kind: "lair",
  spawns: ["minotaur chieftain"],
  lair: { map: 1, room: 11, name: "Large Wooden Room", bosses: ["minotaur chieftain"] },
  bosses: [{ name: "minotaur chieftain", regen_hours: 2, last_killed: new Date(Date.now() - 30 * 60000).toISOString(), up_in_minutes: 90 }],
  steps: 3,
  exits: [
    { dir: "w", to: { map: 1, room: 10 }, what: "a locked door", mark: 2 },
    { dir: "n", to: { map: 1, room: 12 }, what: "a level gate", mark: 5, barred: true },
  ],
};

describe("a room's card", () => {
  function card(props: Record<string, unknown> = {}) {
    const calls = { ongo: vi.fn(), onstage: vi.fn(), oncentre: vi.fn(), onexit: vi.fn(), onclose: vi.fn() };
    render(RoomCard, { card: lairCard, fallback: "1:11", who: "Kasimir", here: false, lair: true, locked: null, base: null, ...calls, ...props } as never);
    return calls;
  }

  it("names the room, its bosses and when each last fell, and how far it is", () => {
    card();
    expect(screen.getByText("Large Wooden Room")).toBeTruthy();
    expect(screen.getByText("Boss lair")).toBeTruthy();
    // Its map:room stays on the card once it has loaded, beside the kind (C-176 row #73).
    expect(screen.getByTitle("map:room").textContent).toBe("1:11");
    expect(screen.getByText(/last fell to Kasimir 30 m ago · up in 1 h 30 m/)).toBeTruthy();
    expect(screen.getByText("3 rooms from Kasimir")).toBeTruthy();
  });

  it("goes there stopping short of the lair, or walks in unticked", async () => {
    const c = card();
    await fireEvent.click(screen.getByRole("button", { name: "Go here" }));
    expect(c.ongo).toHaveBeenLastCalledWith(true);
    await fireEvent.click(screen.getByLabelText(/stop short/));
    await fireEvent.click(screen.getByRole("button", { name: "Go here" }));
    expect(c.ongo).toHaveBeenLastCalledWith(false);
  });

  it("adds to a loop only with one picked; its exits open their cards", async () => {
    const c = card();
    expect((screen.getByRole("button", { name: "Add to loop" }) as HTMLButtonElement).disabled).toBe(true);
    await fireEvent.click(screen.getByRole("button", { name: "west" }));
    expect(c.onexit).toHaveBeenCalledWith("w");
    expect(screen.getByRole("button", { name: "north" }).getAttribute("title")).toBe("A level gate: this character cannot pass");
    cleanup();
    const d = card({ base: "Gate" });
    await fireEvent.click(screen.getByRole("button", { name: "Add to loop" }));
    expect(d.onstage).toHaveBeenCalled();
  });

  it("says why there is no route, and cannot walk there; a follower cannot walk at all", () => {
    card({ card: { ...lairCard, steps: undefined, no_route: true, why: "the door is locked" } });
    expect(screen.getByText("No route: the door is locked")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Go here" }) as HTMLButtonElement).disabled).toBe(true);
    cleanup();
    card({ locked: "Following Penny: it goes where the party goes" });
    expect((screen.getByRole("button", { name: "Go here" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("waits for the brain with the room's number", () => {
    card({ card: undefined });
    expect(screen.getByText("1:11")).toBeTruthy();
    expect(screen.getByText("Asking the brain…")).toBeTruthy();
  });
});

const lockedDoor: MapExitCard = {
  session: "kas",
  map: 1,
  room: 10,
  dir: "e",
  to: { map: 1, room: 11 },
  kind: "a locked door",
  mark: 2,
  needs: "the obsidian key",
  meets: true,
  has: "on the key ring",
  passes: true,
  does: "Unlocks it with the obsidian key, then opens it",
};

describe("an exit's card", () => {
  function card(props: Record<string, unknown> = {}) {
    const calls = { ongo: vi.fn(), onshort: vi.fn(), onshow: vi.fn(), onclose: vi.fn() };
    render(ExitCard, { card: lockedDoor, fallback: "Locked, east", who: "Kasimir", locked: null, showLabel: "Show where it leads", fromHere: false, ...calls, ...props } as never);
    return calls;
  }

  it("says what it is, what it needs, whether the character has it and what the bot does", async () => {
    const c = card();
    expect(screen.getByText("Locked door, east")).toBeTruthy();
    expect(screen.getByText("Needs the obsidian key")).toBeTruthy();
    expect(screen.getByText("Kasimir has it: on the key ring")).toBeTruthy();
    expect(screen.getByText("Unlocks it with the obsidian key, then opens it")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Go through" }));
    expect(c.ongo).toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "Stop short" }));
    expect(c.onshort).toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "Show where it leads" }));
    expect(c.onshow).toHaveBeenCalled();
  });

  it("cannot be gone through when routes do not take it", () => {
    card({ card: { ...lockedDoor, meets: false, has: undefined, passes: false, does: "Cannot pass: no key" } });
    expect(screen.getByText("Kasimir does not have it")).toBeTruthy();
    expect(screen.getByText("Routes do not take it for Kasimir.")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Go through" }) as HTMLButtonElement).disabled).toBe(true);
  });
});
