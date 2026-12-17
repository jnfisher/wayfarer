// @vitest-environment jsdom
// The new page's shell (C-166): choosing the page, the roster, Pause all and the party's exp
// per hour.
import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import Roster from "../src/shell/Roster.svelte";
import TopBar from "../src/shell/TopBar.svelte";
import {
  addSample,
  doingWord,
  HISTORY_MS,
  MENU,
  ON_THEIR_OWN,
  partyExpPerHour,
  pauseAll,
  pauseAllLabel,
  rate,
  rosterGroups,
  sparkline,
} from "../src/lib/shell";
import { choosePage, PAGE_KEY, pageOf, savePage } from "../src/lib/theme";
import { KEY_ROWS, PAUSE_ALL_KEY } from "../src/lib/keys";
import type { BotState, CharacterState, PartyStatus, SessionInfo } from "../src/proto";

const session = (id: string, name: string, state: SessionInfo["state"] = "realm"): SessionInfo => ({
  id,
  name,
  server: "local",
  state,
  last_seq: 0,
});

/** Six characters: two parties of two, two on their own. */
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

const bot = (state: BotState, extra: Partial<NonNullable<CharacterState["bot"]>> = {}): CharacterState["bot"] => ({
  state,
  mode: "fight_here" as never,
  narration: "",
  ...extra,
});

describe("choosing the page", () => {
  beforeEach(() => localStorage.clear());

  it("reads ?ui=new and ?ui=old from the URL and keeps the choice", () => {
    expect(choosePage("?ui=new", localStorage)).toBe("new");
    expect(localStorage.getItem(PAGE_KEY)).toBe("new");
    expect(pageOf("", localStorage)).toBe("new");
    expect(choosePage("?ui=old", localStorage)).toBe("today");
    expect(localStorage.getItem(PAGE_KEY)).toBe("old");
    expect(pageOf("", localStorage)).toBe("today");
  });

  it("is today's page with nothing asked or kept, and an unknown value changes nothing", () => {
    expect(choosePage("", localStorage)).toBe("today");
    expect(localStorage.getItem(PAGE_KEY)).toBeNull();
    savePage("new", localStorage);
    expect(choosePage("?ui=shiny", localStorage)).toBe("new");
    expect(localStorage.getItem(PAGE_KEY)).toBe("new");
  });

  it("works with storage blocked", () => {
    const blocked = {
      getItem: () => {
        throw new Error("blocked");
      },
      setItem: () => {
        throw new Error("blocked");
      },
    } as unknown as Storage;
    expect(choosePage("?ui=new", blocked)).toBe("new");
    expect(pageOf("", blocked)).toBe("today");
  });
});

describe("the roster", () => {
  afterEach(cleanup);

  it("groups two parties, leader first, and two on their own", () => {
    const groups = rosterGroups(SESSIONS, PARTIES);
    expect(groups.map((g) => [g.title, g.rows.map((r) => r.info.name)])).toEqual([
      ["Cole's party", ["Cole", "Asa"]],
      ["Dara's party", ["Dara", "Eli"]],
      [ON_THEIR_OWN, ["Bree", "Fen"]],
    ]);
    // Each row keeps its place in the gateway's list, for Alt+n.
    expect(groups[0].rows.map((r) => r.index)).toEqual([2, 0]);
  });

  it("leaves out members the gateway no longer lists", () => {
    const parties: PartyStatus[] = [{ party: { id: "p", leader: "x", followers: ["y"] }, members: [] }];
    expect(rosterGroups(SESSIONS.slice(0, 2), parties).map((g) => g.title)).toEqual([ON_THEIR_OWN]);
  });

  it("says in one word what each is doing", () => {
    expect(doingWord(SESSIONS[5], undefined)).toBe("Offline");
    expect(doingWord(session("m", "M", "menu"), undefined)).toBe("At the menu");
    expect(doingWord(SESSIONS[0], {})).toBe("Manual");
    expect(doingWord(SESSIONS[0], { bot: bot("paused") })).toBe("Paused");
    expect(doingWord(SESSIONS[0], { bot: bot("running", { doing: "attacking large rat" }) })).toBe("Fighting");
    expect(doingWord(SESSIONS[0], { bot: bot("running", { doing: "healing Bree" }) })).toBe("Healing");
    expect(doingWord(SESSIONS[0], { bot: bot("running"), resting: true })).toBe("Resting");
    expect(doingWord(SESSIONS[0], { bot: bot("running") })).toBe("Waiting");
  });

  it("shows each group and focuses on a click", async () => {
    const onfocus = vi.fn();
    const characters: Record<string, CharacterState> = {
      a: { hp: 10, hp_max: 40, run: { exp_per_hour: 18_900 } as never, bot: bot("running", { doing: "resting" }) },
    };
    render(Roster, { sessions: SESSIONS, parties: PARTIES, characters, focused: 2, onfocus });
    const party = screen.getByRole("region", { name: "Cole's party" });
    const asa = within(party).getByRole("button", { name: /Asa/ });
    expect(asa.textContent).toContain("18.9k exp/h · Resting");
    expect(within(party).getByRole("button", { name: /Cole/ }).getAttribute("aria-current")).toBe("true");
    expect(within(screen.getByRole("region", { name: ON_THEIR_OWN })).getAllByRole("button")).toHaveLength(2);
    await fireEvent.click(asa);
    expect(onfocus).toHaveBeenCalledWith(0);
  });
});

describe("Pause all", () => {
  // a, c and e run a loop; b is off; d was paused before.
  const looping = { task: "loop" as never };
  const characters: Record<string, CharacterState> = {
    a: { bot: bot("running", looping) },
    b: { bot: bot("stopped") },
    c: { bot: bot("running", looping) },
    d: { bot: bot("paused", looping) },
    e: { bot: bot("running", looping) },
  };
  const held = (...ids: string[]) => ids.map((id) => ({ id, route: true }));

  it("pauses the running ones, then resumes only those", () => {
    const first = pauseAll(SESSIONS, characters, []);
    expect(first.send).toEqual([
      ["a", "pause"],
      ["c", "pause"],
      ["e", "pause"],
    ]);
    expect(first.held).toEqual(held("a", "c", "e"));

    // The brain reports them paused; d was paused before and stays so.
    const after = {
      ...characters,
      a: { bot: bot("paused", looping) },
      c: { bot: bot("paused", looping) },
      e: { bot: bot("paused", looping) },
    };
    expect(pauseAllLabel(after, first.held)).toBe("Resume 3");
    const second = pauseAll(SESSIONS, after, first.held);
    expect(second.send).toEqual([
      ["a", "resume"],
      ["c", "resume"],
      ["e", "resume"],
    ]);
    expect(second.held).toEqual([]);
  });

  it("holds a running bot with no route as off, and starts it again", () => {
    // b is on with no loop or Go to: F9's pause turns it off, so it is held while stopped.
    const chars = { ...characters, b: { bot: bot("running") } };
    const first = pauseAll(SESSIONS, chars, []);
    expect(first.send).toEqual([
      ["a", "pause"],
      ["b", "pause"],
      ["c", "pause"],
      ["e", "pause"],
    ]);
    expect(first.held).toContainEqual({ id: "b", route: false });

    const after = {
      ...chars,
      a: { bot: bot("paused", looping) },
      b: { bot: bot("stopped") },
      c: { bot: bot("paused", looping) },
      e: { bot: bot("paused", looping) },
    };
    expect(pauseAllLabel(after, first.held)).toBe("Resume 4");
    expect(pauseAll(SESSIONS, after, first.held).send).toEqual([
      ["a", "resume"],
      ["b", "start"],
      ["c", "resume"],
      ["e", "resume"],
    ]);
    // A routeless bot that is paused (not off) is not held: it was not paused by Pause all.
    expect(pauseAllLabel({ ...after, b: { bot: bot("paused") } }, [{ id: "b", route: false }])).toBe("Pause all");
  });

  it("lets go of a bot resumed or stopped by hand meanwhile", () => {
    const after = {
      ...characters,
      a: { bot: bot("paused", looping) },
      c: { bot: bot("running", looping) },
      e: { bot: bot("stopped") },
    };
    expect(pauseAllLabel(after, held("a", "c", "e"))).toBe("Resume 1");
    expect(pauseAll(SESSIONS, after, held("a", "c", "e")).send).toEqual([["a", "resume"]]);
    // Holding none still paused, it pauses again: c is running.
    const none = { ...after, a: { bot: bot("running", looping) } };
    expect(pauseAllLabel(none, held("a", "c", "e"))).toBe("Pause all");
    expect(pauseAll(SESSIONS, none, held("e")).send).toEqual([
      ["a", "pause"],
      ["c", "pause"],
    ]);
  });

  it("is Shift+F9 in the key table", () => {
    expect(PAUSE_ALL_KEY).toBe("F9");
    expect(KEY_ROWS.some((r) => r.keys.startsWith("Shift+F9"))).toBe(true);
  });
});

describe("the party's exp per hour", () => {
  it("is the sum over the characters in the realm", () => {
    const characters: Record<string, CharacterState> = {
      a: { run: { exp_per_hour: 18_900 } as never },
      b: { run: { exp_per_hour: 12_100 } as never },
      c: {},
      f: { run: { exp_per_hour: 5_000 } as never }, // Fen is offline: not counted.
    };
    expect(partyExpPerHour(SESSIONS, characters)).toBe(31_000);
    expect(rate(31_000)).toBe("31.0k");
    expect(rate(850)).toBe("850");
    expect(rate(undefined)).toBe("—");
  });

  it("keeps an hour of samples for its line", () => {
    let h = addSample([], 0, 10);
    h = addSample(h, HISTORY_MS / 2, 20);
    h = addSample(h, HISTORY_MS + 1, 30);
    expect(h.map(([, v]) => v)).toEqual([20, 30]);
    expect(sparkline(h.slice(0, 1), 0, 60, 16)).toBe("");
    expect(sparkline(h, HISTORY_MS + 1, 60, 16).split(" ")).toHaveLength(2);
  });
});

describe("the top bar", () => {
  afterEach(cleanup);

  function mount(pauseLabel = "Pause all") {
    const onpauseall = vi.fn();
    const onmenu = vi.fn();
    const onview = vi.fn();
    render(TopBar, {
      view: "command",
      onview,
      expRate: 31_000,
      history: [],
      now: 0,
      pauseLabel,
      pauseDisabled: false,
      status: "open",
      active: null,
      onpauseall,
      onmenu,
    });
    return { onpauseall, onmenu, onview };
  }

  it("has Command first, lit, and Play, Damage and Combat beside it", async () => {
    const { onview } = mount();
    const views = within(screen.getByRole("navigation", { name: "Views" })).getAllByRole("button");
    expect(views.map((b) => b.textContent)).toEqual(["Command", "Play", "Damage", "Combat"]);
    expect(views[0].getAttribute("aria-current")).toBe("page");
    expect(views[1].getAttribute("aria-current")).toBeNull();
    await fireEvent.click(views[1]);
    expect(onview).toHaveBeenCalledWith("play");
    await fireEvent.click(views[2]);
    expect(onview).toHaveBeenCalledWith("damage");
    await fireEvent.click(views[3]);
    expect(onview).toHaveBeenCalledWith("combat");
  });

  it("shows the party's rate and Pause all", async () => {
    const { onpauseall } = mount("Resume 4");
    expect(screen.getByText("31.0k")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: /Resume 4/ }));
    expect(onpauseall).toHaveBeenCalledOnce();
  });

  it("has every panel in its menu, the themes and the way back", async () => {
    const { onmenu } = mount();
    await fireEvent.click(screen.getByRole("button", { name: "Menu" }));
    const menu = screen.getByRole("menu", { name: "Menu" });
    const items = within(menu)
      .getAllByRole("menuitem")
      .map((b) => b.querySelector("span")!.textContent);
    expect(items).toEqual([
      "Map",
      "Parties",
      "Blessings",
      "Monster rules",
      "Gear planner",
      "Stats",
      "Settings",
      "Accounts",
      "Dev",
      "Help",
      "Old page",
    ]);
    expect(within(menu).getAllByRole("menuitemradio")).toHaveLength(4);
    await fireEvent.click(within(menu).getByRole("menuitem", { name: /Old page/ }));
    expect(onmenu).toHaveBeenCalledWith("old");
    expect(MENU.find((m) => m.item === "parties")!.keys).toBe("Alt+P");
  });

  it("closes the menu on Esc with focus still on the Menu button", async () => {
    mount();
    const button = screen.getByRole("button", { name: "Menu" });
    await fireEvent.click(button);
    expect(screen.queryByRole("menu")).toBeTruthy();
    await fireEvent.keyDown(button, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
  });
});
