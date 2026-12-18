// @vitest-environment jsdom
// The Combat view (C-173): a row per source from `CombatStats` (a chain, an area spell, a
// weapon's spell, a shield, an opening and a weave), the element totals, what was taken, each
// monster with its fights and elements, and the view drawn from a `combat_detail`.
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import Combat from "../src/combat/Combat.svelte";
import Sources from "../src/combat/Sources.svelte";
import {
  attackers,
  damagePerMana,
  elementTotals,
  fightsByMonster,
  foeElements,
  headline,
  heldNames,
  monsterRows,
  ratioText,
  sourceRows,
  takenKinds,
} from "../src/lib/combat";
import { attackDamage } from "../src/lib/command";
import type { CombatDetailMessage } from "../src/lib/combat-zoom";
import { fightsKey, type FightsMessage } from "../src/lib/damage";
import type { GatewayClient } from "../src/lib/gateway";
import type { AttackRow, CombatStats, FoeRow, PartyStatus } from "../src/proto";

afterEach(cleanup);

function attack(over: Partial<AttackRow>): AttackRow {
  return {
    kind: "cast",
    tries: 0,
    hits: 0,
    crits: 0,
    misses: 0,
    dodged: 0,
    glances: 0,
    resisted: 0,
    min: 0,
    max: 0,
    avg_tenths: 0,
    mana: 0,
    per_mana_hundredths: 0,
    casts: 0,
    lines: 0,
    elements: [],
    area_seen: 0,
    ...over,
  };
}

function foe(over: Partial<FoeRow>): FoeRow {
  return { name: "rat", kills: 0, exp: 0, rounds: 0, dealt: 0, taken: 0, blows: 0, hits: 0, elements: [], ...over };
}

// The brain's rows as C-159 sends them: a spell's `hits` are its casts, its average is per line.
/** Elemental fury: 10 casts, 30 lines (a link each of stone, lightning, fire), 40 a line. */
const FURY = attack({
  name: "elemental fury",
  tries: 12,
  hits: 10,
  resisted: 2,
  casts: 10,
  lines: 30,
  min: 20,
  max: 60,
  avg_tenths: 400,
  mana: 110,
  per_mana_hundredths: 1090,
  elements: [
    { element: 2, damage: 500 },
    { element: 3, damage: 400 },
    { element: 1, damage: 300 },
  ],
});
/** Earthquake: 8 casts, the room holding 32 monsters over them, 150 a line. */
const QUAKE = attack({
  name: "earthquake",
  tries: 8,
  hits: 8,
  casts: 8,
  lines: 8,
  min: 100,
  max: 200,
  avg_tenths: 1500,
  mana: 240,
  per_mana_hundredths: 500,
  area_seen: 32,
  elements: [{ element: 2, damage: 1200 }],
});
/** A sword's fireburst, 2 procs of 50; no mana. */
const PROC = attack({
  kind: "proc",
  name: "flaming sword: fireburst",
  tries: 2,
  hits: 2,
  casts: 2,
  lines: 2,
  min: 40,
  max: 60,
  avg_tenths: 500,
  elements: [{ element: 1, damage: 100 }],
});
const SWING = attack({ kind: "swing", tries: 40, hits: 30, crits: 3, misses: 8, dodged: 2, glances: 2, min: 1, max: 20, avg_tenths: 100 });
const SHIELD = attack({ kind: "shield", tries: 5, hits: 5, min: 2, max: 6, avg_tenths: 40 });

const STATS: CombatStats = {
  since: "2026-12-17T10:00:00Z",
  swings: 40,
  accuracy_per_mille: 800,
  crit_rate_per_mille: 100,
  rows: [
    { kind: "hit", count: 27, per_mille: 675, min: 1, max: 15, avg_tenths: 90 },
    { kind: "crit", count: 3, per_mille: 75, min: 15, max: 20, avg_tenths: 190 },
    { kind: "cast", count: 48, per_mille: 0, min: 20, max: 200, avg_tenths: 500 },
    { kind: "opening", count: 4, per_mille: 133, min: 5, max: 15, avg_tenths: 100 },
    { kind: "weave", count: 2, per_mille: 66, min: 10, max: 30, avg_tenths: 200 },
  ],
  misses: 8,
  dodged: 2,
  glances: 2,
  backstab_tries: 0,
  backstab_crits: 0,
  cast_misses: 2,
  cast_accuracy_per_mille: 900,
  round: { kind: "round", count: 20, per_mille: 0, min: 10, max: 400, avg_tenths: 1615 },
  kills: 12,
  flees: 1,
  lowest_hp: 41,
  lowest_mana: 12,
  weaves_resisted: 1,
  spell_kills: 9,
  intercepts: 0,
  no_weave: [],
  attacks: [SWING, QUAKE, FURY, PROC, SHIELD],
  taken: {
    blows: 20,
    hits: 10,
    misses: 6,
    dodged: 3,
    deflected: 1,
    min: 2,
    max: 12,
    avg_tenths: 60,
    spell_hits: 2,
    spell_damage: 50,
    elements: [{ element: 1, damage: 50 }],
  },
  monsters: [
    // Lava elemental: stone hurt it more than usual, fire less.
    foe({
      name: "lava elemental",
      kills: 6,
      exp: 600,
      rounds: 12,
      dealt: 1500,
      taken: 80,
      blows: 12,
      hits: 6,
      elements: [
        { element: 2, damage: 1000 },
        { element: 3, damage: 200 },
        { element: 1, damage: 0 },
      ],
    }),
    foe({ name: "magma worm", kills: 6, exp: 300, rounds: 8, dealt: 900, taken: 30, blows: 8, hits: 4, elements: [{ element: 2, damage: 700 }] }),
  ],
  elements: [
    { element: 2, damage: 1700 },
    { element: 3, damage: 400 },
    { element: 1, damage: 400 },
  ],
};

describe("the sources", () => {
  const rows = sourceRows(STATS);
  const by = (label: string) => rows.find((r) => r.label === label)!;

  it("are a row each, the most damage first, with their shares of the whole", () => {
    // Fury 1200 (30 lines of 40), earthquake 1200, swing 300, fireburst 100, opening 40,
    // weave 40, shield 20; on a tie the more tries first.
    expect(rows.map((r) => r.label)).toEqual([
      "elemental fury",
      "earthquake",
      "swing",
      "flaming sword: fireburst",
      "opening",
      "weave",
      "shield",
    ]);
    expect(rows.reduce((n, r) => n + r.share, 0)).toBeCloseTo(1);
    expect(by("earthquake").share).toBeCloseTo(1200 / 2900);
  });

  it("count a chain as one cast with a line a link, and open it to its strikes by element", () => {
    const fury = by("elemental fury");
    expect(fury.shape).toBe("chain");
    expect(fury).toMatchObject({ damage: 1200, casts: 10, lines: 30, perCast: 120, mana: 110, perMana: 10.9, resists: 2 });
    expect(fury.strikes.map((s) => [s.element, s.damage])).toEqual([
      [2, 500],
      [3, 400],
      [1, 300],
    ]);
    expect(fury.strikes[0].share).toBeCloseTo(500 / 1200);
    expect(fury.strikes[0].perCast).toBe(50);
    // The Command view's attacks count it the same way (the average is per line).
    expect(attackDamage(FURY)).toBe(1200);
  });

  it("show an area spell's seen damage, and about what it did to the room apart", () => {
    const quake = by("earthquake");
    expect(quake.shape).toBe("area");
    expect(quake.damage).toBe(1200);
    expect(quake.targets).toBe(4);
    expect(quake.about).toBe(4800);
    // The estimate is in no total.
    expect(headline(STATS, rows).total).toBe(2900);
    expect(quake.strikes).toEqual([]);
  });

  it("name a weapon's spell for its item, with no mana and so no damage per mana", () => {
    const proc = by("flaming sword: fireburst");
    expect(proc.shape).toBe("weapon spell");
    expect(proc).toMatchObject({ damage: 100, casts: 2, lines: 2 });
    expect(proc.mana).toBeUndefined();
    expect(proc.perMana).toBeUndefined();
  });

  it("keep a shield, an opening and a weave as sources of their own", () => {
    expect(by("shield")).toMatchObject({ shape: "shield", damage: 20, hits: 5 });
    expect(by("shield").casts).toBeUndefined();
    expect(by("opening")).toMatchObject({ shape: "opening", damage: 40, tries: 4 });
    expect(by("weave")).toMatchObject({ shape: "weave", damage: 40, tries: 3, resists: 1 });
    expect(by("swing")).toMatchObject({ damage: 300, misses: 8, dodged: 2, glances: 2, crits: 3, avg: 10 });
  });

  it("give damage per mana over the spells with mana only", () => {
    // (1200 + 1200) / (110 + 240)
    expect(damagePerMana(rows)).toBeCloseTo(2400 / 350);
    expect(headline(STATS, rows)).toMatchObject({ perRound: 161.5, casts: 18, kills: 12, spellKills: 9, taken: 110 });
  });

  it("draw no damage per mana for a row with no mana", () => {
    render(Sources, { rows, total: 2900 });
    const cell = (label: string) =>
      document.querySelector(`tr[data-source="${label}"] td[data-per-mana]`)?.textContent?.trim();
    expect(cell("flaming sword: fireburst")).toBe("");
    expect(cell("swing")).toBe("");
    expect(cell("elemental fury")).toBe("10.90");
  });

  it("open a chain's row to its strikes", async () => {
    render(Sources, { rows, total: 2900 });
    expect(document.querySelectorAll("tr[data-strike]")).toHaveLength(0);
    await fireEvent.click(screen.getByRole("button", { name: "▸" }));
    expect([...document.querySelectorAll("tr[data-strike]")].map((r) => r.getAttribute("data-strike"))).toEqual([
      "stone",
      "lightning",
      "fire",
    ]);
    // An area spell's estimate is marked, with why.
    expect(screen.getByText("about 4,800").getAttribute("title")).toMatch(/^About: an area spell's line/);
  });
});

describe("the elements", () => {
  it("total the spells' elements, blows as physical and the rest as no element", () => {
    const totals = elementTotals(STATS);
    // Stone 1700, physical 340 (swings 300, openings 40), fire 400, lightning 400, none 60
    // (shield 20, weave 40).
    expect(totals.map((t) => [t.label, t.damage])).toEqual([
      ["stone", 1700],
      ["lightning", 400],
      ["fire", 400],
      ["physical", 340],
      ["no element", 60],
    ]);
    expect(totals.reduce((n, t) => n + t.share, 0)).toBeCloseTo(1);
    expect(totals[0].token).toBe("--element-stone");
  });

  it("say which hurt a monster most and least against the character's mix, with enough rounds", () => {
    const [lava, worm] = STATS.monsters;
    const { most, least } = foeElements(STATS, lava);
    // Stone is 68% of the character's spell damage and 83% of the lava elemental's.
    expect(most?.name).toBe("stone");
    expect(most?.ratio).toBeCloseTo(1000 / 1200 / (1700 / 2500));
    expect(least?.name).toBe("fire");
    expect(ratioText(least!)).toBe("fire 0.0× (immune?)");
    // Eight rounds are too few.
    expect(foeElements(STATS, worm)).toEqual({});
  });
});

describe("what was taken", () => {
  it("by kind: blows, then spells by element", () => {
    const kinds = takenKinds(STATS.taken);
    expect(kinds.map((k) => [k.key, k.damage, k.count])).toEqual([
      ["blows", 60, 20],
      ["e1", 50, 2],
    ]);
  });

  it("by attacker, the most first", () => {
    const by = attackers(STATS.monsters);
    expect(by.map((a) => a.name)).toEqual(["lava elemental", "magma worm"]);
    expect(by[0]).toMatchObject({ taken: 80, hitRate: "50%", perRound: "6.7" });
  });
});

describe("the monsters", () => {
  const f = {
    type: "fights",
    session: "elsabet",
    since: STATS.since,
    members: ["elsabet"],
    fights: 9,
    rounds: [],
    one_round: [
      { held: "3–4 magma worm", times: 5, damage: 0, per_kill: 0, exp_each: 0 },
      { held: "lava elemental, magma worm", times: 2, damage: 0, per_kill: 0, exp_each: 0 },
    ],
    longer: 3,
    longer_rounds_tenths: 30,
    longer_rows: [{ held: "2 lava elemental" }, { held: "lava elemental" }],
    round_ms: 5000,
  } as unknown as FightsMessage;

  it("read the names out of what a room held", () => {
    expect(heldNames("3–4 magma worm, fire giant")).toEqual(["magma worm", "fire giant"]);
    expect(heldNames("2 lava elemental")).toEqual(["lava elemental"]);
  });

  it("count their fights from the fights record, short when it lists only the newest", () => {
    const { counts, floor } = fightsByMonster(f);
    expect(counts.get("magma worm")).toBe(7);
    expect(counts.get("lava elemental")).toBe(4);
    expect(floor).toBe(true);
    const rows = monsterRows(STATS, f);
    expect(rows.map((r) => [r.name, r.fights, r.kills, r.roundsPerKill])).toEqual([
      ["lava elemental", "4+", "6", "2.0"],
      ["magma worm", "7+", "6", "1.3"],
    ]);
    expect(rows[0].most?.name).toBe("stone");
    expect(monsterRows(STATS)[0].fights).toBe("");
  });
});

describe("the view", () => {
  const PARTY: PartyStatus[] = [
    { party: { id: "p", name: "p", leader: "elsabet", followers: ["waychecka"] }, members: [] } as unknown as PartyStatus,
  ];
  const names = { elsabet: "Elsabet", waychecka: "Waychecka" };
const SESSIONS = (["elsabet", "waychecka"] as const).map((id) => ({ id, name: names[id], server: "local", state: "realm" as const, last_seq: 0 }));

  function client() {
    return {
      requestCombatDetail: vi.fn(() => true),
      requestStats: vi.fn(() => true),
      requestFights: vi.fn(() => true),
      resetStats: vi.fn(() => true),
    };
  }

  it("asks for the party's numbers over the window and draws the focused character's", async () => {
    const c = client();
    const onscope = vi.fn();
    const props = {
      sessions: SESSIONS,
      parties: PARTY,
      names,
      characters: {},
      focusedId: "elsabet",
      client: c as unknown as GatewayClient,
      details: {} as Record<string, CombatDetailMessage>,
      fights: {} as Record<string, FightsMessage>,
      stats: {},
      live: true,
      offline: null,
      onscope,
    };
    const view = render(Combat, props);
    expect(c.requestCombatDetail).toHaveBeenCalledWith("elsabet", "reset");
    expect(c.requestCombatDetail).toHaveBeenCalledWith("waychecka", "reset");
    expect(c.requestStats).toHaveBeenCalledWith("elsabet");
    expect(screen.getByText("Asking the brain…")).toBeTruthy();
    const detail: CombatDetailMessage = {
      type: "combat_detail",
      session: "elsabet",
      window: "reset",
      stats: STATS,
      hists: [{ kind: "round", values: [[100, 3], [200, 4]] }],
    };
    await view.rerender({ ...props, details: { "elsabet:reset": detail } });
    // The fights over the same window, for each monster's fights.
    expect(c.requestFights).toHaveBeenCalledWith("elsabet", false, STATS.since);
    expect(screen.getByText("Sources")).toBeTruthy();
    expect(document.querySelector('tr[data-source="elemental fury"]')).toBeTruthy();
    expect(document.querySelector('[data-element="stone"]')).toBeTruthy();
    expect(document.querySelector('tr[data-foe="lava elemental"]')).toBeTruthy();
    expect(document.querySelector('tr[data-party="Waychecka"]')).toBeTruthy();
    expect(document.querySelector('[data-tile="round"] b')?.textContent).toBe("161.5");
    expect(document.querySelector('[data-tile="round"] .dim')?.textContent).toMatch(/^median 200 · 20 rounds/);
    await view.rerender({ ...props, details: { "elsabet:reset": detail }, fights: { [fightsKey("elsabet", false)]: { ...({} as FightsMessage), since: STATS.since, one_round: [], longer: 0, longer_rows: [] } as FightsMessage } });
    expect(document.querySelector('tr[data-foe="lava elemental"] td:nth-child(2)')?.textContent).toBe("0");
    // Another window asks again.
    await fireEvent.click(screen.getByRole("button", { name: "last hour" }));
    expect(c.requestCombatDetail).toHaveBeenCalledWith("elsabet", "hour");
    // A member's tab shows it, Play's focus left as it is.
    await fireEvent.click(screen.getByRole("tab", { name: "Waychecka" }));
    expect(onscope).toHaveBeenCalledWith({ group: "party p", member: "waychecka" });
  });

  it("resets the combat numbers and asks for them again", async () => {
    const c = client();
    const detail: CombatDetailMessage = { type: "combat_detail", session: "elsabet", window: "reset", stats: STATS, hists: [] };
    render(Combat, {
      sessions: SESSIONS,
      parties: [],
      names,
      characters: {},
      focusedId: "elsabet",
      client: c as unknown as GatewayClient,
      details: { "elsabet:reset": detail },
      fights: {},
      stats: {},
      live: true,
      offline: null,
    });
    await fireEvent.click(screen.getByRole("button", { name: "Reset combat" }));
    expect(c.resetStats).toHaveBeenCalledWith("elsabet", "combat");
  });

  it("Refresh asks again now for the focused character's run, numbers and fights (C-176 row #105)", async () => {
    const c = client();
    const detail: CombatDetailMessage = { type: "combat_detail", session: "elsabet", window: "reset", stats: STATS, hists: [] };
    render(Combat, {
      sessions: SESSIONS,
      parties: PARTY,
      names,
      characters: {},
      focusedId: "elsabet",
      client: c as unknown as GatewayClient,
      details: { "elsabet:reset": detail },
      fights: {},
      stats: {},
      live: true,
      offline: null,
    });
    c.requestStats.mockClear();
    c.requestCombatDetail.mockClear();
    c.requestFights.mockClear();
    // Shown without a run too: there is nothing to reset, but something to ask for.
    expect(screen.queryByRole("button", { name: "Reset run" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
    expect(c.requestStats.mock.calls).toEqual([["elsabet"]]);
    expect(c.requestCombatDetail.mock.calls).toEqual([["elsabet", "reset"]]);
    expect(c.requestFights.mock.calls).toEqual([["elsabet", false, STATS.since]]);
  });
});
