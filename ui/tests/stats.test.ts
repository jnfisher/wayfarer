// The stats numbers the Combat view shows (lib/stats.ts): rates, durations, the time spent, the
// combat table and the coins stashed.
import { describe, expect, it } from "vitest";
import {
  age,
  takenLine,
  combatLines,
  combatSummary,
  count,
  duration,
  efficiency,
  perCent,
  sparkline,
  stashLines,
  startedAt,
  tenths,
  timeLines,
  type Stats,
} from "../src/lib/stats";
import type { TimeSpent } from "../src/proto";

describe("the combat numbers", () => {
  const combat: NonNullable<Stats["combat"]> = {
    since: "2026-10-24T10:00:00Z",
    swings: 20,
    accuracy_per_mille: 800,
    crit_rate_per_mille: 125,
    rows: [
      { kind: "hit", count: 12, per_mille: 600, min: 21, max: 84, avg_tenths: 525 },
      { kind: "crit", count: 1, per_mille: 50, min: 120, max: 120, avg_tenths: 1200 },
      { kind: "backstab", count: 2, per_mille: 100, min: 60, max: 90, avg_tenths: 750 },
    ],
    misses: 4,
    dodged: 1,
    glances: 1,
    backstab_tries: 3,
    backstab_crits: 1,
    cast_misses: 0,
    cast_accuracy_per_mille: 0,
    round: { kind: "round", count: 14, per_mille: 0, min: 0, max: 150, avg_tenths: 481 },
    kills: 5,
    flees: 1,
    lowest_hp: 41,
    weaves_resisted: 0,
    spell_kills: 0,
    intercepts: 0,
    no_weave: [],
    attacks: [],
    monsters: [],
    elements: [],
  };

  it("formats rates, tenths and ages", () => {
    expect(perCent(714)).toBe("71.4%");
    expect(tenths(525)).toBe("52.5");
    const now = new Date("2026-10-24T13:12:00Z");
    expect(age("2026-10-24T10:00:00Z", now)).toBe("3h 12m");
    expect(age("2026-10-24T13:00:00Z", now)).toBe("12m");
    expect(age("2026-10-22T10:00:00Z", now)).toBe("2d 3h");
  });

  it("lists MegaMud's rows, leaving out those with nothing counted", () => {
    const l = combatLines(combat);
    expect(l.map((x) => x.label)).toEqual(["miss", "hit", "crit", "bs", "glance", "round"]);
    expect(l[0]).toMatchObject({ count: "4", share: "20.0%", note: "1 dodged" });
    expect(l[1]).toMatchObject({ count: "12", share: "60.0%", range: "21-84", avg: "52.5" });
    expect(l[3].note).toBe("2/3 landed, 1 crit");
    expect(l[5]).toMatchObject({ count: "14", share: "", range: "0-150", avg: "48.1" });
    // No cast row without casts.
    expect(l.some((x) => x.label === "cast")).toBe(false);
  });

  it("adds Quicksilver 1.20's openings, weaves, spell kills and intercepts", () => {
    const qs = {
      ...combat,
      rows: [
        ...combat.rows,
        { kind: "opening", count: 2, per_mille: 153, min: 23, max: 31, avg_tenths: 270 },
        { kind: "weave", count: 3, per_mille: 230, min: 0, max: 75, avg_tenths: 383 },
      ],
      weaves_resisted: 1,
      spell_kills: 2,
      intercepts: 4,
      no_weave: ["ghost"],
    };
    const l = combatLines(qs);
    expect(l.map((x) => x.label)).toEqual(["miss", "hit", "crit", "bs", "opening", "weave", "glance", "round"]);
    expect(l[4]).toMatchObject({ count: "2", share: "15.3%", range: "23-31", note: "per hit" });
    expect(l[5]).toMatchObject({ count: "3", share: "23.0%", note: "1 resisted" });
    expect(combatSummary(qs)).toBe(
      "killed 5 (2 by spell) · fled 1 · took 4 for the ward · lowest hp 41 · never woven into: ghost",
    );
    expect(combatSummary(combat)).toBe("killed 5 · fled 1 · lowest hp 41");
  });

});

describe("the blows taken", () => {
  it("says how they came out (C-124)", () => {
    const taken = { blows: 200, hits: 90, misses: 60, dodged: 30, deflected: 20, min: 4, max: 61, avg_tenths: 183, spell_hits: 0, spell_damage: 0, elements: [] };
    expect(takenLine(taken)).toBe(
      "took 200 blows · 45.0% hit · 30.0% missed · 15.0% dodged · 10.0% deflected · 4-61, avg 18.3",
    );
  });
});

describe("where the time went", () => {
  const time: TimeSpent = {
    fight_secs: 1200,
    flee_secs: 0,
    rest_secs: 600,
    walk_secs: 420,
    upkeep_secs: 60,
    wait_secs: 300,
    paused_secs: 120,
    away_secs: 0,
  };

  it("formats durations", () => {
    expect(duration(45)).toBe("45s");
    expect(duration(725)).toBe("12m 5s");
    expect(duration(4680)).toBe("1h 18m");
    expect(duration(1200)).toBe("20m");
  });

  it("lists the kinds biggest first, leaving out those with none", () => {
    const l = timeLines(time);
    expect(l.map((x) => x.kind)).toEqual(["fight", "rest", "walk", "wait", "paused", "upkeep"]);
    expect(l[0]).toMatchObject({ label: "fighting", pct: 44, secs: 1200 });
    expect(l.reduce((s, x) => s + x.share, 0)).toBeCloseTo(100);
    expect(timeLines({ ...time, fight_secs: 0, rest_secs: 0, walk_secs: 0, upkeep_secs: 0, wait_secs: 0, paused_secs: 0 })).toEqual([]);
  });

  it("works out kills an hour, exp a minute fighting and the time per kill", () => {
    // 2,580 s playing (paused left out), 12 kills, 3,000 exp.
    const e = efficiency(time, 12, 3000, 2700 + 600);
    expect(e.killsPerHour).toBe("17");
    expect(e.expPerFightMinute).toBe("150");
    expect(e.perKill).toEqual({ fight: "1m 40s", rest: "50s", between: "1m" });
    expect(e.unseen).toBe("10m");
    const none = efficiency(time, 0, 0, 2700);
    expect(none.perKill).toBeUndefined();
    expect(none.unseen).toBeUndefined();
  });

});

describe("the coins stashed", () => {
  const stashed = [
    { room: "15:12", gold: 1200, silver: 40, copper: 300 },
    { room: "1:2150", gold: 76, silver: 0, copper: 6 },
  ];

  it("sums the rooms and leaves out the coins with none", () => {
    expect(stashLines(undefined)).toBeUndefined();
    expect(stashLines([{ room: "15:12", gold: 0, silver: 0, copper: 0 }])).toBeUndefined();
    expect(stashLines(stashed)).toEqual({
      total: "1,276g 40s 306c",
      rooms: [
        { room: "15:12", coins: "1,200g 40s 300c" },
        { room: "1:2150", coins: "76g 6c" },
      ],
    });
  });

});

describe("the stats helpers", () => {
  it("draws exp over time scaled to the highest gain", () => {
    expect(sparkline([])).toBe("");
    expect(sparkline([{ at: "", exp: 5 }])).toBe("");
    expect(sparkline([{ at: "", exp: 5 }, { at: "" }, { at: "", exp: 5 }])).toBe("▁▁");
    expect(sparkline([0, 10, 20, 70].map((exp) => ({ at: "", exp })))).toBe("▁▂▃█");
    expect(sparkline([0, 1, 2, 3].map((exp) => ({ at: "", exp })), 2)).toBe("▁█");
  });

  it("formats times and counts", () => {
    const local = new Date(2026, 9, 19, 9, 5);
    expect(startedAt(local.toISOString(), new Date(2026, 9, 19, 23, 0))).toBe("09:05");
    expect(startedAt(local.toISOString(), new Date(2026, 9, 20, 1, 0))).toBe("10/19 09:05");
    expect(startedAt("not a time")).toBe("not a time");
    expect(count(1234567)).toBe("1,234,567");
  });
});
