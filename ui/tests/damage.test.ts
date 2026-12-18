// @vitest-environment jsdom
// The Damage view (C-172): the meter's shares, rounds to clear a room, the one-round groups,
// per round against per second, the estimates marked, and the view drawn from an answer.
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import Damage from "../src/damage/Damage.svelte";
import {
  combatShare,
  fightsKey,
  fightsQuery,
  groupLines,
  inUnits,
  longerLines,
  meter,
  meterInput,
  oneRoundSummary,
  openerText,
  roundsLines,
  sourceKind,
  stackPaths,
  timeGoes,
  timeSeries,
  type FightsMessage,
} from "../src/lib/damage";
import type { GatewayClient } from "../src/lib/gateway";
import type { FightRow, MemberDamage, PartyStatus, TimeSpent } from "../src/proto";

afterEach(cleanup);

const names = { elsabet: "Elsabet", waychecka: "Waychecka" };
const SESSIONS = (["elsabet", "waychecka"] as const).map((id) => ({ id, name: names[id], server: "local", state: "realm" as const, last_seq: 0 }));

/** Elsabet: an earthquake that hit the room, and a fury; Waychecka: swings. */
const ELSABET: MemberDamage = {
  member: "elsabet",
  damage: 300,
  taken: 20,
  sources: [
    { kind: "cast", name: "earthquake", damage: 200, lines: 4, about: 500 },
    { kind: "cast", name: "elemental fury", damage: 100, lines: 4 },
  ],
};
const WAYCHECKA: MemberDamage = {
  member: "waychecka",
  damage: 100,
  taken: 60,
  sources: [
    { kind: "swing", damage: 80, lines: 8 },
    { kind: "proc", name: "blade of balance: chaos", damage: 20, lines: 2 },
  ],
};

function fights(over: Partial<FightsMessage> = {}): FightsMessage {
  return {
    type: "fights",
    session: "elsabet",
    party: true,
    since: "2026-12-16T20:00:00Z",
    members: ["elsabet", "waychecka"],
    fights: 61,
    rounds: [
      { rounds: "1", fights: 38 },
      { rounds: "2", fights: 11 },
      { rounds: "3-5", fights: 7 },
      { rounds: "6+", fights: 5 },
    ],
    one_round: [
      {
        held: "5 magma worm",
        times: 14,
        damage: 742,
        per_kill: 148,
        overkill_per_mille: 340,
        overkill_of: 14,
        opened_by: { member: "elsabet", kind: "cast", name: "earthquake", lines: 1 },
        exp_each: 4600,
      },
      {
        held: "lava elemental",
        times: 9,
        damage: 231,
        per_kill: 231,
        overkill_per_mille: 90,
        overkill_of: 3,
        opened_by: { member: "elsabet", kind: "cast", name: "elemental fury", lines: 2 },
        exp_each: 1120,
      },
      {
        held: "magma worm",
        times: 4,
        damage: 171,
        per_kill: 171,
        opened_by: { member: "waychecka", kind: "swing", lines: 2 },
        exp_each: 920,
      },
    ],
    longer: 1,
    longer_rounds_tenths: 70,
    longer_rows: [longer()],
    round_ms: 5000,
    fought_rounds: 10,
    totals: [WAYCHECKA, ELSABET],
    minutes: [
      { at: "2026-12-16T20:00:00Z", rounds: 2, damage: [200, 100] },
      { at: "2026-12-16T20:02:00Z", rounds: 1, damage: [50, 0] },
    ],
    marks: [{ at: "2026-12-16T20:01:30Z", kind: "moved", area: "Lava Cavern" }],
    ...over,
  };
}

function longer(over: Partial<FightRow> = {}): FightRow {
  return {
    started_at: "2026-12-16T21:41:00Z",
    held: "2 lava elemental, fire giant",
    rounds: 7,
    damage: 3367,
    per_round: 481,
    taken: 644,
    kills: 3,
    exp: 5000,
    result: "fled",
    who: "waychecka",
    hp_percent: 27,
    members: [
      { ...ELSABET, damage: 1435 },
      { ...WAYCHECKA, damage: 1932 - 0 },
    ],
    ...over,
  };
}

describe("the meter", () => {
  it("shares the party's damage between two members, split by source", () => {
    const m = meter([WAYCHECKA, ELSABET], 10, "round", 5000, names);
    expect(m.rows.map((r) => [r.name, r.per, Math.round(r.share * 100), r.width])).toEqual([
      ["Elsabet", 30, 75, 1],
      ["Waychecka", 10, 25, 1 / 3],
    ]);
    expect(m.total).toBe(40);
    // Elsabet's earthquake is an area spell; the fury a single one.
    expect(m.rows[0].segments.map((s) => [s.kind, s.share])).toEqual([
      ["area", 2 / 3],
      ["single", 1 / 3],
    ]);
    expect(m.rows[1].segments.map((s) => s.kind)).toEqual(["proc", "swings"]);
    expect(m.rows.map((r) => r.taken)).toEqual([2, 6]);
    expect(m.kinds).toEqual(["area", "single", "proc", "swings"]);
  });

  it("leaves a kind out of the legend when it did no damage", () => {
    const missed = { ...WAYCHECKA, sources: [...WAYCHECKA.sources, { kind: "weave", damage: 0, lines: 2 }] };
    expect(meter([missed, ELSABET], 10, "round", 5000, names).kinds).toEqual(["area", "single", "proc", "swings"]);
  });

  it("marks the area spell's estimate apart, in no total", () => {
    const m = meter([ELSABET, WAYCHECKA], 10, "round", 5000, names);
    // 300 seen; the earthquake about 500 rather than 200: about 600 over 10 rounds.
    expect(m.rows[0].per).toBe(30);
    expect(m.rows[0].about).toBe(60);
    expect(m.rows[1].about).toBeUndefined();
    expect(m.total).toBe(40);
    expect(m.about).toBe(70);
    // No area spell, no estimate.
    expect(meter([WAYCHECKA], 10, "round", 5000, names).about).toBeUndefined();
  });

  it("takes this fight from the one going on, else the last", () => {
    const f = fights({ last: longer({ rounds: 2 }) });
    expect(meterInput(f, "fight").rounds).toBe(2);
    const going = fights({ last: longer({ rounds: 2 }), under_way: [longer({ rounds: 3, result: "under_way" })] });
    expect(meterInput(going, "fight").rounds).toBe(3);
    expect(meterInput(f, "run")).toEqual({ members: [WAYCHECKA, ELSABET], rounds: 10 });
  });

  it("says how much of the window was fighting", () => {
    // 10 rounds of 5 s in ten minutes.
    expect(combatShare(10, 5000, 600_000)).toBe("50 s of 10 m");
    expect(combatShare(792, 5000, 102 * 60_000)).toBe("1 h 6 m of 1 h 42 m");
    expect(combatShare(0, 5000, undefined)).toBe("none");
  });
});

describe("units", () => {
  it("per round and per second agree through the round's length", () => {
    expect(inUnits(352, "round", 5000)).toBe(352);
    expect(inUnits(352, "second", 5000)).toBeCloseTo(70.4);
    // A server with another round: the brain says.
    expect(inUnits(100, "second", 4000)).toBe(25);
    const perRound = meter([ELSABET, WAYCHECKA], 10, "round", 5000, names);
    const perSecond = meter([ELSABET, WAYCHECKA], 10, "second", 5000, names);
    expect(perSecond.total * 5).toBeCloseTo(perRound.total);
    perRound.rows.forEach((r, i) => {
      expect(perSecond.rows[i].per * 5).toBeCloseTo(r.per);
      expect(perSecond.rows[i].about !== undefined).toBe(r.about !== undefined);
    });
    // The share is the same in either unit.
    expect(perSecond.rows.map((r) => r.share)).toEqual(perRound.rows.map((r) => r.share));
    const s = timeSeries(fights(), "second", names);
    const r = timeSeries(fights(), "round", names);
    expect(s.points[0].values.map((v) => v * 5)).toEqual(r.points[0].values);
  });
});

describe("rounds to clear a room", () => {
  it("is the share of fights in each bin", () => {
    expect(roundsLines(fights().rounds).map((l) => [l.label, l.fights, Math.round(l.share * 100)])).toEqual([
      ["1 round", 38, 62],
      ["2", 11, 18],
      ["3–5", 7, 11],
      ["6+", 5, 8],
    ]);
    expect(oneRoundSummary(fights())).toBe("38 of 61 · 62%");
    expect(oneRoundSummary(fights({ fights: 0 }))).toBe("none yet");
  });
});

describe("the one-round fights", () => {
  it("are grouped by what the room held, with who opened and with what", () => {
    const g = groupLines(fights().one_round, names);
    expect(g.map((l) => [l.held, l.times, l.perKill, l.expEach])).toEqual([
      ["5 magma worm", 14, 148, 4600],
      ["lava elemental", 9, 231, 1120],
      ["magma worm", 4, 171, 920],
    ]);
    expect(g.map((l) => l.opener && `${l.opener.name} ${l.opener.what}`)).toEqual([
      "Elsabet earthquake",
      "Elsabet elemental fury ×2",
      "Waychecka 2 swings",
    ]);
  });

  it("marks an overkill known for only some of the fights as about", () => {
    const g = groupLines(fights().one_round, names);
    expect(g[0].overkill).toMatchObject({ pct: 34, about: false });
    expect(g[1].overkill).toMatchObject({ pct: 9, about: true });
    expect(g[1].overkill?.title).toMatch(/^About: known for 3 of the 9 fights/);
    // Not known at all: none, not zero.
    expect(g[2].overkill).toBeUndefined();
  });

  it("says an opener in words", () => {
    expect(openerText({ member: "a", kind: "swing", lines: 1 })).toBe("1 swing");
    expect(openerText({ member: "a", kind: "backstab", lines: 1 })).toBe("backstab");
    expect(openerText({ member: "a", kind: "proc", name: "blade: chaos", lines: 1 })).toBe("blade: chaos");
  });
});

describe("the longer fights", () => {
  it("are rows with the top member, how it ended and the estimate", () => {
    const [r] = longerLines([longer()], "round", 5000, names);
    expect(r.per).toBe(481);
    expect(r.top).toEqual({ name: "Elsabet", per: 205 });
    expect(r.result).toBe("Waychecka fled at 27%");
    expect(r.tone).toBe("warn");
    // The earthquake's 300 unseen over 7 rounds.
    expect(r.about).toBeCloseTo((3367 + 300) / 7);
    const [alone] = longerLines([longer({ members: [WAYCHECKA], result: "cleared", who: undefined })], "round", 5000, names);
    expect(alone.top).toBeUndefined();
    expect(alone.about).toBeUndefined();
    expect(alone.result).toBe("cleared");
  });
});

describe("damage per round over time", () => {
  it("stacks the members per minute over the rounds, a minute with no fight no point", () => {
    const s = timeSeries(fights(), "round", names);
    expect(s.members).toEqual(["Elsabet", "Waychecka"]);
    expect(s.points.map((p) => p.values)).toEqual([
      [100, 50],
      [50, 0],
    ]);
    expect(s.max).toBe(150);
    expect(s.marks).toEqual([{ at: Date.parse("2026-12-16T20:01:30Z"), kind: "moved", label: "moved to Lava Cavern" }]);
    const paths = stackPaths(s, 300, 100);
    expect(paths).toHaveLength(2);
    // The bottom band rises to Elsabet's share at the first point: 100 of 150.
    expect(paths[0].startsWith("M0,33.3")).toBe(true);
    expect(paths[1].startsWith("M0,0")).toBe(true);
  });

  it("sums a long run into steps of several minutes", () => {
    const minutes = Array.from({ length: 300 }, (_, i) => ({
      at: new Date(Date.parse("2026-12-16T20:00:00Z") + i * 60_000).toISOString().replace(".000", ""),
      rounds: 1,
      damage: [10, 0],
    }));
    const s = timeSeries(fights({ minutes }), "round", names);
    expect(s.step).toBe(3);
    expect(s.points).toHaveLength(100);
    expect(s.points[0].values).toEqual([10, 0]);
  });

  it("keeps the brain's steps of several minutes as they come", () => {
    const minutes = Array.from({ length: 112 }, (_, i) => ({
      at: new Date(Date.parse("2026-12-16T20:00:00Z") + i * 9 * 60_000).toISOString().replace(".000", ""),
      rounds: 9,
      damage: [90, 0],
    }));
    const s = timeSeries(fights({ minutes, minute_step: 9 }), "round", names);
    expect(s.step).toBe(9);
    expect(s.points).toHaveLength(112);
    expect(s.points[0].values).toEqual([10, 0]);
    expect(s.to - s.from).toBe(112 * 9 * 60_000);
  });
});

describe("where the time goes", () => {
  const t = (over: Partial<TimeSpent>): TimeSpent => ({
    fight_secs: 0,
    flee_secs: 0,
    rest_secs: 0,
    walk_secs: 0,
    upkeep_secs: 0,
    wait_secs: 0,
    paused_secs: 0,
    away_secs: 0,
    ...over,
  });

  it("sums the members' time and says what sets the pace", () => {
    const g = timeGoes([t({ fight_secs: 300, rest_secs: 1200, walk_secs: 600, paused_secs: 999 }), t({ flee_secs: 100, wait_secs: 400 }), undefined]);
    expect(g.secs).toBe(2600);
    expect(g.lines.map((l) => [l.kind, l.secs])).toEqual([
      ["rest", 1200],
      ["walk", 600],
      ["wait", 400],
      ["fight", 400],
      ["upkeep", 0],
    ]);
    expect(g.sentence).toBe("Fighting is 15% of the time, resting 46%: the time between fights sets the pace more than damage does.");
    expect(timeGoes([t({ fight_secs: 600, rest_secs: 100 })]).sentence).toMatch(/^Fighting is 86% of the time: killing faster/);
    expect(timeGoes([]).sentence).toBe("No run time counted yet.");
  });
});

describe("the window", () => {
  it("asks for ten minutes, or the run from its first member's start", () => {
    const now = Date.parse("2026-12-16T21:42:00Z");
    expect(fightsQuery("ten", now, [])).toEqual({ since: "2026-12-16T21:32:00Z" });
    expect(fightsQuery("fight", now, [])).toEqual({ since: "2026-12-16T21:32:00Z" });
    expect(fightsQuery("run", now, ["2026-12-16T20:10:00Z", undefined, "2026-12-16T20:00:00Z"])).toEqual({
      since: "2026-12-16T20:00:00Z",
    });
    expect(fightsQuery("run", now, [undefined])).toEqual({});
    expect(sourceKind({ kind: "opening", damage: 1, lines: 1 })).toBe("swings");
  });
});

describe("the view", () => {
  const PARTY: PartyStatus[] = [
    {
      party: { id: "p", name: "p", leader: "elsabet", followers: ["waychecka"] },
      members: [],
    } as unknown as PartyStatus,
  ];

  function client() {
    return { requestFights: vi.fn(() => true), requestStats: vi.fn(() => true) };
  }

  it("asks for the party's fights and draws them, the estimate marked and the unseen said once", async () => {
    const c = client();
    const onscope = vi.fn();
    const props = {
      onscope,
      sessions: SESSIONS,
      parties: PARTY,
      names,
      characters: {},
      focusedId: "elsabet",
      client: c as unknown as GatewayClient,
      fights: {} as Record<string, FightsMessage>,
      stats: {},
      live: true,
      offline: null,
    };
    const view = render(Damage, props);
    expect(c.requestFights).toHaveBeenCalledWith("elsabet", true, undefined);
    expect(c.requestStats).toHaveBeenCalledWith("waychecka");
    expect(screen.getByText("Asking the brain…")).toBeTruthy();
    // A new parties message and a snapshot that change neither the party nor a run ask
    // nothing again.
    const calls = c.requestFights.mock.calls.length;
    await view.rerender({ ...props, parties: [...PARTY], characters: { elsabet: {} as never } });
    expect(c.requestFights.mock.calls.length).toBe(calls);
    // The run has no start: every fight kept, `since` absent.
    const f = fights({ since: undefined });
    await view.rerender({ ...props, fights: { [fightsKey("elsabet", true)]: f } });
    expect(screen.getByText("Party meter")).toBeTruthy();
    expect(screen.getByText("38 of 61 · 62%")).toBeTruthy();
    expect(screen.getByText("Waychecka fled at 27%")).toBeTruthy();
    expect(screen.getAllByText(/Healing is not counted yet/)).toHaveLength(1);
    // Elsabet's area spell: about, with why.
    const about = screen.getAllByTitle(/^About: an area spell's line/);
    expect(about.length).toBeGreaterThan(0);
    // Per second: the total is a fifth.
    await fireEvent.click(screen.getByRole("button", { name: "per second" }));
    expect(screen.getByText("8")).toBeTruthy();
    // One member alone: the pill asks App, which keeps the choice and hands it back.
    await fireEvent.click(screen.getByRole("tab", { name: "Waychecka" }));
    expect(onscope).toHaveBeenCalledWith({ group: "party p", member: "waychecka" });
    await view.rerender({ ...props, follow: false, scope: { group: "party p", member: "waychecka" } });
    expect(c.requestFights).toHaveBeenLastCalledWith("waychecka", false, undefined);
  });

  it("shows the frames with no fights yet, not a blank page", async () => {
    const empty = fights({
      since: undefined,
      fights: 0,
      rounds: ["1", "2", "3-5", "6+"].map((r) => ({ rounds: r, fights: 0 })),
      one_round: [],
      longer: 0,
      longer_rounds_tenths: 0,
      longer_rows: [],
      fought_rounds: 0,
      totals: [],
      minutes: [],
      marks: [],
    });
    render(Damage, {
      sessions: SESSIONS,
      parties: [],
      names,
      characters: {},
      focusedId: "elsabet",
      client: client() as unknown as GatewayClient,
      fights: { [fightsKey("elsabet", true)]: empty },
      stats: {},
      live: true,
      offline: null,
    });
    expect(screen.getByText("Party meter")).toBeTruthy();
    expect(screen.getAllByText("No fights yet.").length).toBeGreaterThanOrEqual(3);
    expect(screen.getByText("Rounds to clear a room")).toBeTruthy();
    expect(screen.getByText("No run time counted yet.")).toBeTruthy();
  });
});
