// @vitest-environment jsdom
// Reader (C-169): a recorded stretch of events (a room, a fight with a spell, talk, a line no
// pattern knows, a death, a clear-screen) gives the expected rows, the unknown line as its
// text; a clear-screen pauses Reader until the next prompt, and keys mode pauses it too.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  eventsVersion,
  loadViews,
  pauseText,
  READER_KEY,
  readerPause,
  RowCache,
  saveViews,
  spansOf,
  toRows,
  type ReaderEvent,
  type Row,
} from "../src/lib/reader";
import Reader from "../src/play/Reader.svelte";
import Pane from "../src/play/Pane.svelte";
import { addEvent, emptyDevLog } from "../src/lib/state";
import PaneHeader from "../src/play/PaneHeader.svelte";
import type { CharacterState } from "../src/proto";

// xterm needs a real canvas; the pane's terminal is not under test here.
vi.mock("@xterm/xterm", () => ({
  Terminal: class {
    options: Record<string, unknown> = {};
    rows = 24;
    cols = 80;
    loadAddon() {}
    open() {}
    onData() {}
    focus() {}
    resize() {}
    write() {}
    reset() {}
    dispose() {}
  },
}));
vi.mock("@xterm/addon-fit", () => ({ FitAddon: class { proposeDimensions() { return { cols: 80, rows: 24 }; } } }));
vi.mock("@xterm/addon-webgl", () => ({
  WebglAddon: class {
    constructor() {
      throw new Error("no webgl in tests");
    }
  },
}));
vi.mock("@xterm/xterm/css/xterm.css", () => ({}));

/** The fixture's events, with ids as the dev panel gives them. */
function stretch(): ReaderEvent[] {
  const raw = JSON.parse(readFileSync(join(__dirname, "fixtures/reader/events.json"), "utf8"));
  return (raw as Omit<ReaderEvent, "id">[]).map((e, i) => ({ ...e, id: i + 1 }));
}

const plain = (r: Row) => ("spans" in r ? r.spans.map((s) => s.text).join("") : "");

/** One short line a row, to compare the whole stretch at once. */
function brief(r: Row): string {
  switch (r.kind) {
    case "room":
      return `room ${r.title} | ${r.desc.slice(0, 19)}… | here ${r.here.map((c) => c.name).join(", ")} | exits ${r.exits.join(", ")}`;
    case "blow":
      return `blow ${plain(r)} | ${r.miss ? "miss" : `${r.amount} ${r.took}${r.spell ? " spell" : ""}`}`;
    case "talk":
      return `talk ${r.who} ${r.how}: ${r.msg}`;
    case "command":
      return `> ${r.text}`;
    case "divider":
      return `-- ${r.text}`;
    case "note":
      return `${r.tone} ${plain(r)}`;
    case "screen":
      return "screen";
    case "text":
      return `text ${plain(r)}`;
  }
}

describe("Reader's rows", () => {
  it("draws the stretch: the room as a card, blows with their amounts, talk, the unknown line as text", () => {
    expect(toRows(stretch()).map(brief)).toEqual([
      "> sw",
      "room Arena | Sand covers the flo… | here Thornwyn, giant rat | exits north, south",
      "> c mmis rat",
      "-- Combat engaged",
      "blow You fire a magic missile at giant rat | 7 foe spell",
      "blow You punch giant rat | 2 foe",
      "blow You swing at giant rat! | miss",
      "blow The giant rat bites you | 5 you",
      "blow Thornwyn whaps giant rat | 4 foe",
      "talk Bob gossips: anyone selling a torch?",
      "talk Thornwyn says: nice one",
      "talk Thornwyn telepaths: @heal",
      "text A cold wind howls through the stands.",
      "blow You punch giant rat | 3 foe",
      "death The giant rat falls to the ground with a tortured squeak.",
      "exp You gain 13 experience.",
      "-- Combat off",
      "> get copper",
      "loot You picked up 9 copper farthings",
      "blow The giant rat bites you | 40 you",
      "death You have been killed!",
      "screen",
      "text Strength:   50",
    ]);
  });

  it("keeps every line the game sent but the prompts, in order", () => {
    const events = stretch();
    const rows = toRows(events);
    const room = events.filter((e) => e.cat === "room").length - 1; // the title is the card
    const prompts = events.filter((e) => e.name === "prompt").length;
    expect(rows.length).toBe(events.length - prompts - room);
    const keys = rows.map((r) => r.key);
    expect(keys).toEqual([...keys].sort((a, b) => a - b));
  });

  it("draws a line in the game's colours, carried from the line before", () => {
    const rows = toRows(stretch());
    const unknown = rows.find((r) => r.kind === "text" && plain(r).startsWith("A cold wind"));
    expect(unknown && "spans" in unknown ? unknown.spans : null).toEqual([
      { text: "A cold wind howls through the stands.", colour: "lightgray" },
    ]);
    const pen = { fg: null, bold: false };
    expect(spansOf("Also here: Kas, orc.", [[0, "0;35"], [11, "0;36"], [14, "0;35"], [16, "1;35"], [19, "0"]], pen)).toEqual([
      { text: "Also here: ", colour: "magenta" },
      { text: "Kas", colour: "cyan" },
      { text: ", ", colour: "magenta" },
      { text: "orc", colour: "lightmagenta" },
      { text: ".", colour: null },
    ]);
    // A line with no colours of its own is in the colour the last left in force.
    expect(spansOf("more", undefined, { fg: 3, bold: true })).toEqual([{ text: "more", colour: "yellow" }]);
  });

  it("takes who is here from the brain for the room the character is in, hostile ones marked", () => {
    const here = { players: [{ name: "Thornwyn" }], monsters: [{ name: "giant rat", count: 2, hostile: true }] };
    const [room] = toRows(stretch(), { here, title: "Arena" }).filter((r) => r.kind === "room");
    expect(room.kind === "room" && room.here).toEqual([
      { name: "Thornwyn", player: true },
      { name: "giant rat", count: 2, hostile: true, boss: undefined },
    ]);
    // Another room's card keeps the names its line gave.
    const [other] = toRows(stretch(), { here, title: "Elsewhere" }).filter((r) => r.kind === "room");
    expect(other.kind === "room" && other.here.map((c) => c.name)).toEqual(["Thornwyn", "giant rat"]);
  });

  it("gives a blow on a player the player's colour, and an event it does not know its text", () => {
    const e = (name: string, fields: Record<string, unknown>, line: string, id: number): ReaderEvent => ({
      id,
      seq: 1,
      line_no: id,
      name,
      cat: "combat",
      fields,
      line,
    });
    const rows = toRows(
      [
        e("mon_hits_other", { mon: "orc", victim: "Thornwyn", dmg: "6" }, "The orc slashes Thornwyn for 6 damage!", 1),
        e("other_hits", { who: "Asa", target: "Thornwyn", dmg: "3" }, "Asa punches Thornwyn for 3 damage!", 2),
        e("a_name_not_yet_made", { x: "1" }, "Something new happens.", 3),
      ],
      { players: ["thornwyn"] },
    );
    expect(rows.map(brief)).toEqual([
      "blow The orc slashes Thornwyn | 6 player",
      "blow Asa punches Thornwyn | 3 player",
      "text Something new happens.",
    ]);
  });
});

describe("Reader's rows, kept between builds", () => {
  it("gives the rows a build from scratch gives, a few events at a time", () => {
    const events = stretch();
    const here = { players: [{ name: "Thornwyn" }], monsters: [{ name: "giant rat", count: 1, hostile: true }] };
    const ctx = { here, title: "Arena" };
    const cache = new RowCache();
    const list: ReaderEvent[] = [];
    for (const e of events) {
      list.push(e);
      expect(cache.build(list, ctx)).toEqual(toRows(list, ctx));
    }
  });

  it("keeps a row it did not change the same object, and gives the same list when nothing changed", () => {
    const events = stretch();
    const cache = new RowCache();
    const list = events.slice(0, 4); // the echo, the title, the first description line
    const before = cache.build(list, {});
    const [command, room] = before;
    expect(room.kind).toBe("room");
    expect(cache.build(list, {})).toBe(before);
    // More of the room: the command row is kept, the card is a new object.
    list.push(...events.slice(4, 12));
    const after = cache.build(list, {});
    expect(after[0]).toBe(command);
    expect(after[1]).not.toBe(room);
    expect(after[1].kind === "room" && after[1].exits).toEqual(["north", "south"]);
    const fight = after.slice(2);
    list.push(...events.slice(12, 14));
    const more = cache.build(list, {});
    expect(more.slice(0, after.length)).toEqual(after);
    after.forEach((r, i) => expect(more[i]).toBe(r));
    expect(fight.length).toBeGreaterThan(0);
  });

  it("drops the rows of events the page dropped, and starts again when the list is cleared", () => {
    const events = stretch();
    const cache = new RowCache();
    const list = events.slice();
    const all = cache.build(list, {});
    list.splice(0, 10);
    const trimmed = cache.build(list, {});
    expect(trimmed[0].key).toBeGreaterThanOrEqual(list[0].id);
    trimmed.forEach((r) => expect(all).toContain(r));
    expect(cache.build([], {})).toEqual([]);
    expect(cache.build(events, {})).toEqual(toRows(events));
  });

  it("says a session's events changed by its newest id", () => {
    expect(eventsVersion(undefined)).toBe(0);
    expect(eventsVersion([])).toBe(0);
    expect(eventsVersion(stretch())).toBe(stretch().length);
  });
});

describe("Reader's pause", () => {
  it("gives way to the terminal at a clear-screen until the next prompt, and in keys mode", () => {
    const events = stretch();
    expect(readerPause(events, false)).toBe("full-screen");
    expect(pauseText("full-screen")).toBe("Reader paused: full-screen");
    const before = events.slice(0, events.findIndex((e) => e.name === "screen"));
    expect(readerPause(before, false)).toBeNull();
    expect(readerPause(before, true)).toBe("keys");
    const back = [...events, { ...events[0], id: 999, line_no: 60 }];
    expect(back[back.length - 1].name).toBe("prompt");
    expect(readerPause(back, false)).toBeNull();
  });
});

describe("the switch, kept per character", () => {
  it("keeps each character's choice and drops what it cannot read", () => {
    const m = new Map<string, string>();
    const storage = { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
    expect(loadViews(storage)).toEqual({});
    saveViews(storage, { a: "reader", b: "terminal" });
    expect(loadViews(storage)).toEqual({ a: "reader", b: "terminal" });
    m.set(READER_KEY, JSON.stringify({ a: "reader", b: "sideways", c: 3 }));
    expect(loadViews(storage)).toEqual({ a: "reader" });
    m.set(READER_KEY, "not json");
    expect(loadViews(storage)).toEqual({});
  });
});

describe("Reader.svelte", () => {
  afterEach(cleanup);

  it("draws the rows under a note that earlier lines are in Terminal, and opens a description", async () => {
    const character = { room_title: "Arena", here: { monsters: [{ name: "giant rat", count: 1, hostile: true }] } } as CharacterState;
    const { container } = render(Reader, { props: { events: stretch(), version: 1, character } });
    expect(screen.getByText("Earlier lines are in Terminal")).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Arena" })).toBeTruthy();
    expect(container.querySelector(".chip.hostile")?.textContent).toBe("giant rat");
    expect([...container.querySelectorAll(".chip.exit")].map((c) => c.textContent)).toEqual(["north", "south"]);
    const amounts = [...container.querySelectorAll(".blow .amount")].map((a) => a.textContent);
    expect(amounts).toEqual(["✦7", "2", "5", "4", "3", "40"]);
    expect(container.querySelector(".blow.miss .amount")).toBeNull();
    expect(screen.getByText("A cold wind howls through the stands.")).toBeTruthy();
    const desc = container.querySelector(".desc")!;
    expect(desc.classList.contains("open")).toBe(false);
    await fireEvent.click(screen.getByRole("button", { name: "more" }));
    expect(desc.classList.contains("open")).toBe(true);
  });
});

describe("the switch on the pane's first row", () => {
  afterEach(cleanup);

  it("says which body is shown, sends the other, and says when Reader is paused", async () => {
    const info = { id: "a", name: "Kasimir", server: "local", state: "realm", last_seq: 0 } as const;
    const client = { requestSpellPlan: () => {} } as never;
    const onview = vi.fn();
    const props = {
      info,
      number: 1,
      character: {},
      client,
      parties: [],
      names: {},
      keys: false,
      alone: false,
      view: "reader" as const,
      paused: null as string | null,
      onview,
      onkeys: vi.fn(),
      onmap: vi.fn(),
      onalone: vi.fn(),
      onhide: vi.fn(),
      onhelp: vi.fn(),
      onroute: vi.fn(),
    };
    const { rerender } = render(PaneHeader, props);
    const reader = screen.getByRole("button", { name: "Reader" });
    expect(reader.getAttribute("aria-pressed")).toBe("true");
    await fireEvent.click(screen.getByRole("button", { name: "Terminal" }));
    expect(onview).toHaveBeenCalledWith("terminal");
    await rerender({ ...props, paused: "Reader paused: full-screen" });
    expect(screen.getByRole("button", { name: "Reader" }).getAttribute("title")).toBe("Reader paused: full-screen");
  });
});

describe("Reader in a pane", () => {
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it("is not built again when the tick is for another character's events", async () => {
    Object.defineProperty(document, "fonts", { value: { load: () => Promise.resolve([]) }, configurable: true });
    vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
    const build = vi.spyOn(RowCache.prototype, "build");
    const log = emptyDevLog();
    const [first, ...rest] = stretch();
    const add = (session: string, e: ReaderEvent) => {
      const { id: _, ...wire } = e;
      addEvent(log, session, wire);
    };
    add("a", first);
    const props = {
      info: { id: "a", name: "Asa", server: "local", state: "realm", last_seq: 0 } as const,
      number: 1,
      focused: false,
      zoom: 1,
      full: false,
      offline: null,
      client: { requestSpellPlan: () => {} } as never,
      sinks: { attach: () => () => {} } as never,
      character: null,
      parties: [],
      names: {},
      keys: false,
      alone: false,
      view: "reader" as const,
      onview: vi.fn(),
      log,
      tick: 1,
      onfocus: vi.fn(),
      oninput: vi.fn(),
      onkeys: vi.fn(),
      onkey: vi.fn(),
      onmap: vi.fn(),
      onalone: vi.fn(),
      onhide: vi.fn(),
      onhelp: vi.fn(),
      onroute: vi.fn(),
    };
    const { rerender } = render(Pane, props);
    expect(screen.getByTestId("reader")).toBeTruthy();
    const calls = build.mock.calls.length;
    expect(calls).toBeGreaterThan(0);
    // Another character's events change: the tick moves, this pane's list does not.
    add("b", rest[0]);
    await rerender({ tick: 2 });
    expect(build.mock.calls.length).toBe(calls);
    // Its own do: built again.
    add("a", rest[0]);
    await rerender({ tick: 3 });
    expect(build.mock.calls.length).toBe(calls + 1);
  });
});
