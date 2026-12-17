// The Play view's panes (C-167): the presets, the grid for one to six, the stored choice, and
// the reading of a prefix on the input line.
import { describe, expect, it } from "vitest";
import {
  inRosterOrder,
  loadPanes,
  MAX_PANES,
  paneChipText,
  paneGrid,
  PANES_KEY,
  panesShown,
  presetPanes,
  readLine,
  rosterOrder,
  savePanes,
  showsMana,
  stateDot,
  targetsOf,
  togglePane,
  type Targets,
} from "../src/lib/panes";
import type { CharacterState, PartyStatus, SessionInfo } from "../src/proto";

const session = (id: string, name: string, state: SessionInfo["state"] = "realm"): SessionInfo => ({
  id,
  name,
  server: "local",
  state,
  last_seq: 0,
});

/** Six characters: Cole leads Asa, Dara leads Eli, Bree and Fen on their own. */
const SESSIONS = [
  session("a", "Asa"),
  session("b", "Bree"),
  session("c", "Cole"),
  session("d", "Dara"),
  session("e", "Eli"),
  session("f", "Fen", "closed"),
];
const PARTIES: PartyStatus[] = [
  { party: { id: "p1", leader: "c", followers: ["a"] }, members: [] },
  { party: { id: "p2", leader: "d", followers: ["e"] }, members: [] },
];
const ORDER = rosterOrder(SESSIONS, PARTIES);

/** A stand-in for localStorage. */
function memory(): Storage {
  const m = new Map<string, string>();
  return {
    getItem: (k: string) => m.get(k) ?? null,
    setItem: (k: string, v: string) => void m.set(k, v),
    removeItem: (k: string) => void m.delete(k),
    clear: () => m.clear(),
    key: () => null,
    length: 0,
  };
}

describe("the roster's order", () => {
  it("is by party, leader first, then those on their own", () => {
    expect(ORDER).toEqual(["c", "a", "d", "e", "b", "f"]);
    expect(inRosterOrder(["b", "a", "x", "a"], ORDER)).toEqual(["a", "b"]);
  });
});

describe("presets", () => {
  const characters: Record<string, CharacterState> = {
    a: { in_combat: true },
    b: { bot: { state: "running", task: { name: "loop" } } as never },
    e: { in_combat: false },
  };

  it("1 up is the focused character", () => {
    expect(presetPanes("one", ORDER, "d", characters, PARTIES)).toEqual(["d"]);
  });

  it("Fighters are those in a fight or on a loop, in the roster's order", () => {
    expect(presetPanes("fighters", ORDER, "d", characters, PARTIES)).toEqual(["a", "b"]);
    // Nobody fighting: the focused one alone.
    expect(presetPanes("fighters", ORDER, "d", {}, PARTIES)).toEqual(["d"]);
  });

  it("Party is the focused character's party; out of one, the character alone", () => {
    expect(presetPanes("party", ORDER, "a", characters, PARTIES)).toEqual(["c", "a"]);
    expect(presetPanes("party", ORDER, "b", characters, PARTIES)).toEqual(["b"]);
  });

  it("All is everyone, six at most", () => {
    expect(presetPanes("all", ORDER, "a", characters, PARTIES)).toEqual(ORDER);
    const many = [...ORDER, "g", "h"];
    expect(presetPanes("all", many, "a", characters, PARTIES)).toHaveLength(MAX_PANES);
  });
});

describe("ticks", () => {
  it("put a character on screen in the roster's order, and take one off", () => {
    expect(togglePane(["c", "b"], "a", ORDER)).toEqual(["c", "a", "b"]);
    expect(togglePane(["c", "a", "b"], "a", ORDER)).toEqual(["c", "b"]);
  });

  it("never take the last pane off, nor put a seventh on", () => {
    expect(togglePane(["c"], "c", ORDER)).toEqual(["c"]);
    expect(togglePane(["1", "2", "3", "4", "5", "6"], "7", ["1", "2", "3", "4", "5", "6", "7"])).toHaveLength(6);
  });
});

describe("the grid", () => {
  it("is one pane, then side by side to three, then two rows", () => {
    expect([1, 2, 3, 4, 5, 6].map(paneGrid)).toEqual([
      { cols: 1, rows: 1 },
      { cols: 2, rows: 1 },
      { cols: 3, rows: 1 },
      { cols: 2, rows: 2 },
      { cols: 3, rows: 2 },
      { cols: 3, rows: 2 },
    ]);
    expect(paneGrid(0)).toEqual({ cols: 0, rows: 0 });
  });
});

describe("the stored choice", () => {
  it("is kept per browser and read back in the roster's order", () => {
    const storage = memory();
    expect(loadPanes(storage)).toBeNull();
    savePanes(storage, ["b", "a"]);
    expect(JSON.parse(storage.getItem(PANES_KEY)!)).toEqual(["b", "a"]);
    expect(panesShown(loadPanes(storage), ORDER, "c")).toEqual(["a", "b"]);
  });

  it("drops those the gateway no longer lists; with nobody left, the focused one", () => {
    expect(panesShown(["gone", "e"], ORDER, "c")).toEqual(["e"]);
    expect(panesShown(["gone"], ORDER, "c")).toEqual(["c"]);
    expect(panesShown(null, ORDER, undefined)).toEqual(["c"]);
  });

  it("ignores what is not a list of ids, and blocked storage", () => {
    const storage = memory();
    storage.setItem(PANES_KEY, '{"a":1}');
    expect(loadPanes(storage)).toBeNull();
    storage.setItem(PANES_KEY, "not json");
    expect(loadPanes(storage)).toBeNull();
    const blocked = {
      getItem: () => {
        throw new Error("blocked");
      },
      setItem: () => {
        throw new Error("blocked");
      },
    };
    expect(loadPanes(blocked)).toBeNull();
    expect(() => savePanes(blocked, ["a"])).not.toThrow();
  });
});

describe("prefixes", () => {
  const sessions = [session("k", "Kasimir"), session("ka", "Kara"), session("e", "Elsabet"), session("w", "Waychecka")];

  it("a pane's number", () => {
    expect(readLine("2:rest", 3, sessions)).toEqual({ address: { kind: "pane", index: 1 }, text: "rest" });
    expect(readLine("2: rest", 3, sessions)).toEqual({ address: { kind: "pane", index: 1 }, text: "rest" });
    // No fourth pane: sent as typed.
    expect(readLine("4:rest", 3, sessions)).toEqual({ address: null, text: "4:rest" });
    expect(readLine("0:rest", 3, sessions)).toEqual({ address: null, text: "0:rest" });
  });

  it("the start of exactly one name, in any case", () => {
    expect(readLine("kas:n", 3, sessions)).toEqual({ address: { kind: "name", id: "k" }, text: "n" });
    expect(readLine("WAY:look", 3, sessions)).toEqual({ address: { kind: "name", id: "w" }, text: "look" });
  });

  it("an ambiguous start is sent as typed", () => {
    expect(readLine("ka:n", 3, sessions)).toEqual({ address: null, text: "ka:n" });
    expect(readLine("zed:n", 3, sessions)).toEqual({ address: null, text: "zed:n" });
  });

  it("party and all", () => {
    expect(readLine("party:n", 3, sessions)).toEqual({ address: { kind: "party" }, text: "n" });
    expect(readLine("all:rest", 3, sessions)).toEqual({ address: { kind: "all" }, text: "rest" });
  });

  it("a line starting \\ is sent without it and never read as a prefix", () => {
    expect(readLine("\\2:rest", 3, sessions)).toEqual({ address: null, text: "2:rest" });
    expect(readLine("\\kas:n", 3, sessions)).toEqual({ address: null, text: "kas:n" });
    expect(readLine("\\\\x", 3, sessions)).toEqual({ address: null, text: "\\x" });
  });

  it("text with a space before the colon, or none before it, is no prefix", () => {
    expect(readLine("gossip hi: all", 3, sessions)).toEqual({ address: null, text: "gossip hi: all" });
    expect(readLine(":rest", 3, sessions)).toEqual({ address: null, text: ":rest" });
    expect(readLine("look", 3, sessions)).toEqual({ address: null, text: "look" });
  });
});

describe("who a line goes to", () => {
  const t: Targets = { shown: ["c", "a", "b"], focused: "a", order: ORDER, parties: PARTIES, inRealm: ["a", "b", "c", "d", "e"] };

  it("by the reach without a prefix", () => {
    expect(targetsOf(null, "focused", t)).toEqual(["a"]);
    expect(targetsOf(null, "shown", t)).toEqual(["c", "a", "b"]);
    expect(targetsOf(null, "party", t)).toEqual(["c", "a"]);
  });

  it("by the prefix, whatever the reach", () => {
    expect(targetsOf({ kind: "pane", index: 2 }, "party", t)).toEqual(["b"]);
    expect(targetsOf({ kind: "name", id: "d" }, "shown", t)).toEqual(["d"]);
    expect(targetsOf({ kind: "party" }, "focused", t)).toEqual(["c", "a"]);
    // Every character in the realm, in the roster's order; Fen is offline.
    expect(targetsOf({ kind: "all" }, "focused", t)).toEqual(["c", "a", "d", "e", "b"]);
  });
});

describe("the pane's header", () => {
  it("says Leading and how many follow, as the tile says Following or Separated", () => {
    expect(paneChipText(PARTIES, "c", { text: "★ Leading: Asa", tone: "leader" })).toBe("Leading 1");
    expect(paneChipText(PARTIES, "a", { text: "Following Cole", tone: "follower" })).toBe("Following Cole");
    expect(paneChipText(PARTIES, "a", { text: "Separated", tone: "warn" })).toBe("Separated");
  });

  it("colours the dot by state", () => {
    expect(stateDot({ state: "realm" }, { bot: { state: "running" } as never, in_combat: true })).toBe("--state-fighting");
    expect(stateDot({ state: "realm" }, { bot: { state: "paused" } as never })).toBe("--state-paused");
    expect(stateDot({ state: "realm" }, {})).toBe("--state-off");
    expect(stateDot({ state: "lost" }, null)).toBe("--state-danger");
  });

  it("has a mana bar only when the class has mana", () => {
    expect(showsMana({ mana: 10, mana_max: 20 })).toBe(true);
    expect(showsMana({ prompt_form: "hp" } as never)).toBe(false);
    expect(showsMana(null)).toBe(false);
  });
});
