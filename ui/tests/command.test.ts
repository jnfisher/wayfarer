// @vitest-environment jsdom
// The Command view (C-170): the cards grouped by party, the alerts, the party's log, the room
// in a few words and the attacks.
import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import Card from "../src/command/Card.svelte";
import Command from "../src/command/Command.svelte";
import {
  ALONE_TITLE,
  attackLines,
  cardAlert,
  cardNarration,
  commandGroups,
  commandOrder,
  damagePerRound,
  duration,
  elementsBySpell,
  fleeLineOf,
  keepRoomCard,
  levelLine,
  partyLog,
  roomCardAt,
  roomCardKey,
  roomWords,
  type CardSlot,
  type LogEvent,
} from "../src/lib/command";
import { Histories } from "../src/lib/input";
import { namesOf } from "../src/lib/parties";
import { emptyDevLog, type DevNote } from "../src/lib/state";
import type { AttackRow, CharacterState, CombatStats, MapRoomCard, PartyStatus, SessionInfo } from "../src/proto";
import type { GatewayClient } from "../src/lib/gateway";

const session = (id: string, name: string, state: SessionInfo["state"] = "realm"): SessionInfo => ({
  id,
  name,
  server: "local",
  state,
  last_seq: 0,
});

type BotPart = Partial<NonNullable<CharacterState["bot"]>>;
const bot = (extra: BotPart = {}): CharacterState["bot"] => ({
  state: "running",
  mode: "fight_here" as never,
  narration: "",
  ...extra,
});

describe("one party of five, one apart", () => {
  const sessions = [
    session("e", "Elsabet"),
    session("w", "Waychecka"),
    session("k", "Kasimir"),
    session("r", "Replay1"),
    session("t", "Thorne"),
  ];
  const names = namesOf(sessions);
  const party: PartyStatus = {
    party: { id: "p1", leader: "e", followers: ["w", "k", "r", "t"], attack_last: "k", guards: [] },
    members: [
      { session: "e", state: "joined", rank: "mid" },
      { session: "w", state: "joined", rank: "front", guarding: "Replay1" },
      { session: "k", state: "joined", rank: "mid" },
      { session: "r", state: "joined", rank: "back", guarded_by: "Waychecka" },
      { session: "t", state: "walking", detail: "2 rooms N", rank: "back" },
    ],
  };
  const characters: Record<string, CharacterState> = {
    e: { room_title: "Lava Cavern", run: { run_started_at: "x", exp_per_hour: 18_900, kills: 0, deaths: 0, flees: 0, rests: 0, exp_gained: 0 } },
    w: { run: { run_started_at: "x", exp_per_hour: 12_100, kills: 0, deaths: 0, flees: 0, rests: 0, exp_gained: 0 } },
  };

  it("draws the members front to back, the leader first among equals, the one apart last", () => {
    const [g] = commandGroups(sessions, [party], characters, names);
    expect(g.kind).toBe("party");
    expect(g.cards.map((c) => c.info.name)).toEqual(["Waychecka", "Elsabet", "Kasimir", "Replay1", "Thorne"]);
    expect(g.cards.map((c) => c.index)).toEqual([0, 1, 2, 3, 4]);
    expect(g.cards[1].leader).toBe(true);
    const thorne = g.cards[4];
    expect(thorne.apart).toBe("walking to Elsabet · 2 rooms N");
    expect(g.cards.slice(0, 4).every((c) => c.apart === null)).toBe(true);
  });

  it("heads the frame with the leader, the room, who is together, and the exp per hour", () => {
    const [g] = commandGroups(sessions, [party], characters, names);
    expect(g.line).toBe("Elsabet leads · Lava Cavern · 4 of 5 together · Thorne separated");
    expect(g.expRate).toBe(31_000);
  });

  it("tags the guard, the guarded, the one attacking last and each rank", () => {
    const [g] = commandGroups(sessions, [party], characters, names);
    const tags = (name: string) => g.cards.find((c) => c.info.name === name)!.tags.map((t) => t.text);
    expect(tags("Waychecka")).toEqual(["guards Replay1", "front rank"]);
    expect(tags("Replay1")).toEqual(["guarded by Waychecka", "back rank"]);
    expect(tags("Kasimir")).toEqual(["attacks last", "middle rank"]);
  });

  it("names a loop and its stop when the leader runs one", () => {
    const loop = {
      ...characters,
      e: { ...characters.e, bot: bot({ task: { loop_id: "l", loop_name: "Graveyard loop", stop: 2, stops: Array(9).fill({ map: 1, room: 1 }), skip: [] } }) },
    };
    const [g] = commandGroups(sessions, [party], loop, names);
    expect(g.line).toMatch(/^Elsabet leads · Graveyard loop · stop 3 of 9 · /);
  });
});

describe("two parties of two and two on their own", () => {
  const sessions = [
    session("a", "Elsabet"),
    session("b", "Waychecka"),
    session("c", "Kasimir"),
    session("d", "Replay1"),
    session("e", "Thorne"),
    session("f", "Replay2"),
  ];
  const names = namesOf(sessions);
  const parties: PartyStatus[] = [
    { party: { id: "p1", leader: "a", followers: ["b"] }, members: [] },
    { party: { id: "p2", leader: "c", followers: ["d"] }, members: [] },
  ];

  it("makes three frames: the parties in the brain's order, then those on their own", () => {
    const groups = commandGroups(sessions, parties, {}, names);
    expect(groups.map((g) => g.title)).toEqual(["Party", "Party", ALONE_TITLE]);
    expect(groups.map((g) => g.cards.map((c) => c.info.name))).toEqual([
      ["Elsabet", "Waychecka"],
      ["Kasimir", "Replay1"],
      ["Thorne", "Replay2"],
    ]);
    expect(groups[0].line).toBe("Elsabet leads · both together");
    expect(groups[1].line).toBe("Kasimir leads · both together");
    expect(groups[2].line).toBe("");
    expect(groups[2].expRate).toBeUndefined();
    expect(commandOrder(groups)).toEqual(["a", "b", "c", "d", "e", "f"]);
  });

  it("leaves out members the gateway no longer lists, and a party with nobody listed", () => {
    const groups = commandGroups(sessions.slice(0, 3), parties, {}, names);
    expect(groups.map((g) => g.cards.map((c) => c.id))).toEqual([["a", "b"], ["c"]]);
    expect(groups[1].line).toBe("Kasimir leads");
    expect(commandGroups([sessions[4]], parties, {}, names).map((g) => g.title)).toEqual([ALONE_TITLE]);
  });

  it("names a dead and a disconnected member in the party's header", () => {
    const sessions2 = sessions.map((s) => (s.id === "d" ? { ...s, state: "lost" as const } : s));
    const chars: Record<string, CharacterState> = {
      b: { hp: 0, hp_max: 600, bot: bot({ state: "stopped", reason: "the character was killed", narration: "Stopped: the character was killed" }) },
    };
    const alerts = Object.fromEntries(sessions2.map((s) => [s.id, cardAlert(s, chars[s.id] ?? {})]));
    const groups = commandGroups(sessions2, parties, chars, names, alerts);
    expect(groups[0].line).toBe("Elsabet leads · 1 of 2 together · Waychecka dead");
    expect(groups[1].line).toBe("Kasimir leads · 1 of 2 together · Replay1 disconnected");
  });
});

describe("alerts", () => {
  const realm = { state: "realm" as const };

  it("dying, and the bot stopped for a death", () => {
    const dying = cardAlert(realm, { hp: -3, hp_max: 330, bot: bot({ narration: "Fight: fire giant" }) });
    expect(dying).toMatchObject({ kind: "dead", label: "Dying", token: "--state-danger", text: "Fight: fire giant" });
    const died = cardAlert(realm, {
      hp: 0,
      hp_max: 330,
      bot: bot({ state: "stopped", reason: "the character was killed", narration: "Stopped: the character was killed" }),
    });
    expect(died).toMatchObject({ kind: "dead", label: "Died", text: "Stopped: the character was killed" });
  });

  it("hung up at its line, in the brain's words", () => {
    const why = "hung up at 18% HP (under 20%): something was hitting it";
    const a = cardAlert({ state: "closed" }, { bot: bot({ state: "stopped", reason: why, narration: `Stopped: ${why}` }) });
    expect(a).toMatchObject({ kind: "hung_up", label: "Hung up", text: `Stopped: ${why}` });
  });

  it("disconnected: the connection lost, or closed", () => {
    expect(cardAlert({ state: "lost" }, {})).toMatchObject({ kind: "disconnected", label: "Connection lost", token: "--state-danger" });
    expect(cardAlert({ state: "closed" }, null)).toMatchObject({ kind: "disconnected", label: "Offline", token: "--state-off" });
    expect(cardAlert({ state: "logon" }, null)).toBeNull();
  });

  it("lost, by the brain's narration or the party's word for the member", () => {
    expect(cardAlert(realm, { bot: bot({ narration: "Waiting: lost in the dark" }) })).toMatchObject({
      kind: "lost",
      text: "Waiting: lost in the dark",
      token: "--state-warning",
    });
    expect(
      cardAlert(realm, { bot: bot({ narration: "Following" }) }, undefined, {
        session: "x",
        state: "separated",
        detail: "lost in the dark",
      }),
    ).toMatchObject({ kind: "lost", text: "Lost: lost in the dark" });
    // Words with "lost" in them that are not being lost.
    expect(cardAlert(realm, { bot: bot({ narration: 'Confused: "n" was lost, sending it again (1/5)' }) })).toBeNull();
  });

  it("under its flee line, only when the line is known and Flee when low is on", () => {
    const c: CharacterState = { hp: 30, hp_max: 100, bot: bot({ narration: "Fleeing north", flee_on: true }) };
    expect(cardAlert(realm, c, 35)).toMatchObject({ kind: "low", label: "Under its flee line (35%)", token: "--state-fleeing" });
    expect(cardAlert(realm, c, 30)).toBeNull();
    expect(cardAlert(realm, c)).toBeNull();
    expect(cardAlert(realm, { hp: 90, hp_max: 100, bot: bot({ flee_on: true }) }, 35)).toBeNull();
    expect(cardAlert(realm, { ...c, bot: bot({ flee_on: false }) }, 35)).toBeNull();
    expect(cardAlert(realm, { ...c, bot: bot({ flee_on: true, boss_mode: true }) }, 35)).toBeNull();
    expect(cardAlert(realm, { hp: 30, hp_max: 100 }, 35)).toBeNull();
  });

  it("reads the flee line from a settings answer", () => {
    expect(fleeLineOf([{ key: "health.rest_below_hp", value: 60 }, { key: "health.flee_below_hp", value: 35 }])).toBe(35);
    expect(fleeLineOf([])).toBeUndefined();
  });
});

describe("the party's log", () => {
  const ev = (id: number, at: number, name: string, line: string, fields: Record<string, unknown> = {}): LogEvent => ({
    id,
    at,
    seq: id,
    line_no: 0,
    name,
    cat: "combat",
    fields,
    line,
  });
  const note = (id: number, at: number, text: string, kind: DevNote["kind"] = "notice"): DevNote => ({ id, at, kind, text });
  const members = [
    { id: "e", name: "Elsabet" },
    { id: "w", name: "Waychecka" },
  ];

  it("merges two members' lines by time, leaving out what it does not know", () => {
    const events = {
      e: [
        ev(1, 1000, "spell_cast_you", "You cast earthquake at lava elemental for 171 damage!", { spell: "earthquake", dmg: 171 }),
        ev(4, 4000, "monster_death", "The lava elemental falls to the ground."),
        ev(5, 4100, "exp_gain", "You gain 1120 experience."),
        ev(7, 6000, "unknown", "Something nobody parses."),
        ev(8, 6100, "room_desc", "The cavern glows."),
      ],
      w: [
        ev(2, 2000, "mon_hits_you", "The fire giant hits you for 41 damage!", { dmg: 41 }),
        ev(3, 3000, "spell_cast_you", "You cast mend on Waychecka, healing 12 damage!", { spell: "mend", amount: 12 }),
        ev(6, 4050, "monster_death", "The lava elemental falls to the ground."),
        ev(9, 7000, "spell_cast_you", "You cast bless on Elsabet!", { spell: "bless" }),
      ],
    };
    const notes = { e: [note(10, 8000, "Fleeing north from the fire giant")], w: [note(11, 9000, "brain restarted", "brain")] };
    const log = partyLog(members, events, notes, new Map([["earthquake", 2]]));
    expect(log.map((e) => [e.id, e.who, e.kind])).toEqual([
      [1, "Elsabet", "cast"],
      [2, "Waychecka", "taken"],
      [3, "Waychecka", "heal"],
      [4, "Elsabet", "kill"],
      [5, "Elsabet", "exp"],
      [10, "Elsabet", "flee"],
    ]);
    expect(log[0]).toMatchObject({ text: "You cast earthquake at lava elemental", chips: [{ amount: 171, element: 2 }] });
    expect(log[1]).toMatchObject({ text: "The fire giant hits you", chips: [{ amount: 41 }] });
    expect(log[2]).toMatchObject({ text: "You cast mend on Waychecka", chips: [{ amount: 12 }] });
  });

  it("keeps a line the room sees twice when it comes again later", () => {
    const line = "The lava elemental falls to the ground.";
    const events = {
      e: [ev(1, 1000, "monster_death", line), ev(3, 20_000, "monster_death", line)],
      w: [ev(2, 1500, "monster_death", line)],
    };
    expect(partyLog(members, events, {}).map((e) => e.id)).toEqual([1, 3]);
  });

  it("keeps one member's own repeats and drops the other member's copies of them", () => {
    const line = "The giant rat falls to the ground.";
    const events = {
      e: [ev(1, 1000, "monster_death", line), ev(2, 1100, "monster_death", line)],
      w: [ev(3, 1050, "monster_death", line), ev(4, 1150, "monster_death", line)],
    };
    expect(partyLog(members, events, {}).map((e) => [e.id, e.who])).toEqual([
      [1, "Elsabet"],
      [2, "Elsabet"],
    ]);
  });

  it("does not drop every later copy of a line once one came with no time", () => {
    const line = "The lava elemental falls to the ground.";
    const first = { ...ev(1, 0, "monster_death", line), at: undefined };
    const events = { e: [first, ev(3, 20_000, "monster_death", line)], w: [{ ...ev(2, 0, "monster_death", line), at: undefined }] };
    expect(partyLog(members, events, {}).map((e) => e.id)).toEqual([1, 3]);
  });

  it("names nobody for a strike in a party, its one member alone", () => {
    const strike = ev(1, 0, "spell_strike", "The streaking meteor strikes orc for 40 damage!", { dmg: 40, spells: ["meteor swarm"] });
    expect(partyLog(members, { e: [strike] }, {})[0].who).toBeUndefined();
    expect(partyLog(members.slice(0, 1), { e: [strike] }, {})[0].who).toBe("Elsabet");
  });

  it("keeps a member's own blows with their amounts, and leaves its misses out", () => {
    const events = {
      e: [
        ev(1, 1000, "you_hit", "You surprise stab big red dragon hatchling for 212 damage!", { dmg: 212, surprise: "surprise" }),
        ev(2, 1100, "you_miss", "You swing at big red dragon hatchling!"),
        ev(3, 1200, "you_hit", "You slash big red dragon hatchling for 31 damage!", { dmg: 31 }),
      ],
    };
    const log = partyLog(members, events, {});
    expect(log.map((e) => [e.id, e.who, e.kind])).toEqual([
      [1, "Elsabet", "hit"],
      [3, "Elsabet", "hit"],
    ]);
    expect(log[0]).toMatchObject({ text: "You surprise stab big red dragon hatchling", chips: [{ amount: 212 }] });
  });

  it("keeps the newest lines only", () => {
    const events = { e: Array.from({ length: 10 }, (_, i) => ev(i + 1, i, "exp_gain", `You gain ${i} experience.`)) };
    expect(partyLog(members, events, {}, new Map(), 3).map((e) => e.id)).toEqual([8, 9, 10]);
  });
});

describe("a card's lines", () => {
  it("the time to the next level at this pace, left out when not known", () => {
    const run = { run_started_at: "x", exp_per_hour: 12_000, kills: 0, deaths: 0, flees: 0, rests: 0, exp_gained: 0 };
    expect(levelLine({ level: 38, exp_next: 1200, run })).toBe("L39 in 6 m");
    expect(levelLine({ level: 36, exp_next: 22_000, run })).toBe("L37 in 1 h 50 m");
    expect(levelLine({ level: 36, exp_next: 22_000 })).toBeNull();
    expect(levelLine({ level: 36, run })).toBeNull();
    expect(duration(14 * 60 + 5)).toBe("14 h");
    expect(duration(72 * 60)).toBe("3 d");
  });

  it("the narration: the bot's line, an errand, or the connection", () => {
    const s = session("a", "A");
    expect(cardNarration(s, { bot: bot({ narration: "Quake the lair" }) })).toBe("Quake the lair");
    expect(cardNarration(s, { errand: "Equipping", bot: bot({ narration: "x" }) })).toBe("Equipping");
    expect(cardNarration(s, {})).toBe("Bot off: you play");
    expect(cardNarration(session("b", "B", "lost"), {})).toBe("Reconnecting");
  });
});

describe("the room in a few words", () => {
  const card = (extra: Partial<MapRoomCard>): MapRoomCard => ({ session: "a", map: 1, room: 2, name: "R", exits: [], ...extra });
  it("says the kind, a lair's bosses, what spawns and how many are in it", () => {
    const here = { monsters: [{ name: "lava elemental", count: 2 }, { name: "fire giant", count: 1 }] };
    expect(roomWords(card({ kind: "lair", lair: { map: 1, room: 2, name: "R", bosses: ["fire giant"] } }), here)).toBe(
      "a lair of fire giant · 3 inside",
    );
    expect(roomWords(card({ spawns: ["orc", "goblin"] }), {})).toBe("spawns orc, goblin · nothing inside");
    expect(roomWords(card({ kind: "shop" }), undefined)).toBe("a shop");
    expect(roomWords(card({}), undefined)).toBe("no spawns");
    expect(roomWords(undefined, undefined)).toBe("");
  });

  it("keeps a room's card when the character goes on and comes back (A, B, A)", () => {
    let cards: Record<string, MapRoomCard> = {};
    cards = keepRoomCard(cards, card({ room: 1, kind: "shop" }));
    cards = keepRoomCard(cards, card({ room: 2, spawns: ["orc"] }));
    // Back in room 1: its card is still there, so nothing need be asked and the words show.
    expect(roomCardAt(cards, "a", { map: 1, room: 1 })?.kind).toBe("shop");
    expect(roomCardAt(cards, "a", { map: 1, room: 2 })?.spawns).toEqual(["orc"]);
    expect(roomCardAt(cards, "b", { map: 1, room: 1 })).toBeUndefined();
    expect(roomCardAt(cards, "a", { map: 1 })).toBeUndefined();
  });

  it("keeps a few rooms' cards, the oldest dropped first", () => {
    let cards: Record<string, MapRoomCard> = {};
    for (const room of [1, 2, 3]) cards = keepRoomCard(cards, card({ room }), 2);
    cards = keepRoomCard(cards, card({ room: 2, kind: "bank" }), 2);
    expect(Object.keys(cards)).toEqual([roomCardKey("a", 1, 3), roomCardKey("a", 1, 2)]);
    expect(roomCardAt(cards, "a", { map: 1, room: 2 })?.kind).toBe("bank");
  });
});

describe("its attacks", () => {
  const row = (extra: Partial<AttackRow>): AttackRow => ({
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
    ...extra,
  });
  const combat = {
    since: "2026-12-16T10:00:00Z",
    round: { kind: "round", count: 10, per_mille: 0, min: 0, max: 0, avg_tenths: 1420 },
    attacks: [
      row({ name: "earthquake", tries: 10, hits: 10, casts: 10, lines: 10, avg_tenths: 1500, area_seen: 40, elements: [{ element: 2, damage: 1500 }] }),
      row({
        name: "elemental fury",
        tries: 5,
        hits: 20,
        casts: 5,
        lines: 20,
        avg_tenths: 400,
        elements: [
          { element: 2, damage: 200 },
          { element: 3, damage: 200 },
          { element: 1, damage: 200 },
          { element: 0, damage: 200 },
        ],
      }),
      row({ kind: "swing", tries: 10, hits: 5, avg_tenths: 200 }),
      row({ kind: "proc", name: "flaming sword: fireburst", tries: 2, hits: 2, casts: 2, lines: 2, avg_tenths: 100, elements: [{ element: 1, damage: 20 }] }),
      row({ name: "unused", tries: 3, resisted: 3 }),
    ],
  } as unknown as CombatStats;

  it("by share of damage, each with its average per cast or swing; an area's estimate apart", () => {
    const lines = attackLines(combat);
    expect(lines.map((l) => l.label)).toEqual(["earthquake", "elemental fury", "attack", "flaming sword: fireburst"]);
    const [quake, fury, swing] = lines;
    expect(quake.damage).toBe(1500);
    expect(quake.per).toBe(150);
    expect(quake.unit).toBe("cast");
    expect(quake.note).toBe("area");
    expect(quake.estimate).toBe(600);
    expect(fury.per).toBe(160);
    expect(fury.note).toBe("chain · 4.0 links");
    expect(fury.elements.map((e) => e.share)).toEqual([0.25, 0.25, 0.25, 0.25]);
    expect(swing).toMatchObject({ unit: "swing", per: 10, note: "swing" });
    expect(lines.reduce((n, l) => n + l.share, 0)).toBeCloseTo(1);
    expect(damagePerRound(combat)).toBe(142);
  });

  it("knows a spell's element from its row when it has one", () => {
    const els = elementsBySpell([combat, undefined]);
    expect(els.get("earthquake")).toBe(2);
    expect(els.has("elemental fury")).toBe(false);
    expect(els.get("fireburst")).toBe(1);
  });
});

describe("the card", () => {
  afterEach(cleanup);

  const slot = (info: SessionInfo, extra: Partial<CardSlot> = {}): CardSlot => ({
    id: info.id,
    info,
    index: 0,
    leader: false,
    apart: null,
    tags: [],
    ...extra,
  });
  const props = (character: CharacterState, extra: Record<string, unknown> = {}) => ({
    slot: slot(session("w", "Waychecka")),
    character,
    alert: null,
    focused: false,
    controls: null,
    onsend: vi.fn(),
    onfocus: vi.fn(),
    onplay: vi.fn(),
    ...extra,
  });

  it("a class without mana has no mana bar", () => {
    render(Card, props({ class: "Warrior", level: 36, hp: 381, hp_max: 624 }));
    expect(screen.getByText("381/624")).toBeTruthy();
    expect(screen.queryByText("Mana")).toBeNull();
    cleanup();
    render(Card, props({ class: "Druid", level: 38, hp: 402, hp_max: 455, mana: 97, mana_max: 210 }));
    expect(screen.getByText("Mana")).toBeTruthy();
    expect(screen.getByText("97/210")).toBeTruthy();
  });

  it("the total exp under the level line, and the rules badge after class and level (C-176)", () => {
    render(Card, props({ class: "Warrior", level: 36, hp: 381, hp_max: 624, exp: 1230, exp_percent: 45 }));
    expect(document.querySelector("[data-exp-total]")?.textContent).toBe("1,230 (45%)");
    expect(document.querySelector(".rules")).toBeNull();
    cleanup();
    render(Card, props({ class: "Warrior", level: 36, rule_set: { rules: "1.20", probes: 1, help: [] } }));
    expect(document.querySelector("[data-exp-total]")?.textContent).toBe("--");
    expect(document.querySelector(".cls")?.textContent).toBe("Warrior 36 1.20");
  });

  it("an alert takes the card and says what happened", () => {
    const alert = cardAlert({ state: "realm" }, { hp: -2, hp_max: 330, bot: bot({ narration: "Died to the fire giant" }) })!;
    render(Card, props({ hp: -2, hp_max: 330 }, { alert }));
    const card = screen.getByRole("article", { name: "Waychecka: Dying" });
    expect(card.classList.contains("alerted")).toBe(true);
    expect(card.style.getPropertyValue("--edge")).toBe("var(--state-danger)");
    expect(screen.getByText("Died to the fire giant")).toBeTruthy();
    expect(screen.getByRole("status").textContent).toContain("Dying");
  });

  it("a click focuses, a double click opens Play", async () => {
    const p = props({});
    render(Card, p);
    await fireEvent.click(screen.getByRole("article"));
    expect(p.onfocus).toHaveBeenCalledOnce();
    await fireEvent.dblClick(screen.getByRole("article"));
    expect(p.onplay).toHaveBeenCalledOnce();
  });
});

describe("the view", () => {
  afterEach(cleanup);

  const sessions = [session("a", "Elsabet"), session("b", "Waychecka"), session("c", "Thorne")];
  const parties: PartyStatus[] = [{ party: { id: "p1", leader: "a", followers: ["b"] }, members: [] }];
  const client = {
    sendLine: vi.fn(() => true),
    botControl: vi.fn(() => true),
    setBossMode: vi.fn(() => true),
    setFlee: vi.fn(() => true),
    setCombat: vi.fn(() => true),
    sessionControl: vi.fn(() => true),
    recoverTo: vi.fn(() => true),
    sysGoto: vi.fn(() => true),
  } as unknown as GatewayClient;

  function mount(focusedId: string | undefined, list = sessions) {
    const onfocus = vi.fn();
    const onplay = vi.fn();
    const log = emptyDevLog();
    log.events.a = [
      { id: 1, at: 0, seq: 1, line_no: 0, name: "exp_gain", cat: "combat", fields: {}, line: "You gain 50 experience." },
    ];
    render(Command, {
      sessions: list,
      characters: {
        a: { class: "Druid", level: 38, hp: 400, hp_max: 455, mana: 90, mana_max: 210, room_title: "Lava Cavern", bot: bot({ narration: "Quake the lair" }) },
        b: { class: "Warrior", level: 36, hp: 381, hp_max: 624 },
        c: {},
      },
      parties,
      names: namesOf(sessions),
      focusedId,
      order: ["a", "b", "c"],
      client,
      log,
      tick: 1,
      stats: {},
      fleeLines: {},
      roomCards: {},
      histories: new Histories(),
      offline: null,
      onfocus,
      onplay,
      onmap: vi.fn(),
      onroute: vi.fn(),
      onhelp: vi.fn(),
    });
    return { onfocus, onplay };
  }

  it("frames the party and those on their own; the focused card carries the controls", async () => {
    const { onfocus } = mount("a");
    const party = screen.getByRole("region", { name: /^Party: Elsabet leads/ });
    expect(within(party).getAllByRole("article").map((a) => a.getAttribute("aria-label"))).toEqual(["Elsabet", "Waychecka"]);
    expect(within(screen.getByRole("region", { name: ALONE_TITLE })).getByRole("article", { name: "Thorne" })).toBeTruthy();
    const elsabet = screen.getByRole("article", { name: "Elsabet" });
    expect(within(elsabet).getByRole("button", { name: "Combat" })).toBeTruthy();
    expect(within(screen.getByRole("article", { name: "Waychecka" })).queryByRole("button", { name: "Combat" })).toBeNull();
    // Below the cards: the room, the party's log and the attacks.
    expect(screen.getByRole("region", { name: "Elsabet's room" }).textContent).toContain("Lava Cavern");
    expect(screen.getByRole("log").textContent).toContain("You gain 50 experience.");
    expect(screen.getByRole("region", { name: "Elsabet's attacks" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("article", { name: "Thorne" }));
    expect(onfocus).toHaveBeenCalledWith("c");
  });

  it("a double click on the focused card's controls works them, and opens no Play", async () => {
    const { onplay } = mount("a");
    const combat = within(screen.getByRole("article", { name: "Elsabet" })).getByRole("button", { name: "Combat" });
    await fireEvent.dblClick(combat);
    expect(onplay).not.toHaveBeenCalled();
    await fireEvent.dblClick(screen.getByRole("article", { name: "Waychecka" }));
    expect(onplay).toHaveBeenCalledWith("b");
  });

  it("sends a typed line to the focused character, and `3:` to the third card", async () => {
    mount("a");
    const input = screen.getByRole("textbox");
    await fireEvent.input(input, { target: { value: "3:rest" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    await new Promise((r) => setTimeout(r, 0));
    expect(client.sendLine).toHaveBeenCalledWith("c", "rest");
  });

  it("calls its reaches by the cards, and every card skips an offline one", async () => {
    mount("a", [...sessions.slice(0, 2), session("c", "Thorne", "closed")]);
    expect(screen.getByRole("button", { name: "focused card" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "every card" }));
    const line = screen.getByRole("group", { name: "Typing to" }).parentElement!;
    const who = [...line.querySelectorAll(".who")].map((e) => e.textContent);
    expect(who).toEqual(["Elsabet", "Waychecka"]);
  });
});
