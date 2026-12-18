// The Command view (C-170, docs/web-ui.md "Command"): a card for every character grouped by
// party, the alerts a card takes, the party's header line, the focused character's room in a
// few words, the party's log and its attacks. Plain functions over the state App.svelte keeps,
// so the tests drive them without Svelte; the components only draw.

import type {
  AttackRow,
  CharacterState,
  CombatStats,
  MapRoomCard,
  MemberStatus,
  PartyRank,
  PartyStatus,
  RoomHere,
  SessionInfo,
} from "../proto";
import { narrationLine } from "./bot";
import type { Names } from "./parties";
import type { ReaderEvent } from "./reader";
import { doingWord, expPerHour } from "./shell";
import type { DevNote } from "./state";

// ---------------------------------------------------------------------------------------------
// Groups and cards

/** A small tag under a card's narration. */
export interface CardTag {
  kind: "guard" | "guarded" | "last" | "rank";
  text: string;
}

/** One card, in its frame. */
export interface CardSlot {
  id: string;
  info: SessionInfo;
  /** Its place in the view, from 0: `Alt+(n+1)` focuses it and `n+1:` on the input line names it. */
  index: number;
  leader: boolean;
  rank?: PartyRank;
  /** Apart from its leader: where it is ("walking to Elsabet · 2 rooms N"); null with the party. */
  apart: string | null;
  tags: CardTag[];
}

export interface CommandGroup {
  /** The party's id, or `alone`. */
  key: string;
  kind: "party" | "alone";
  /** `Party`, or `On their own`. */
  title: string;
  /** For a party: "Elsabet leads · Lava Cavern · both together"; "" for those on their own. */
  line: string;
  /** For a party: its exp per hour, the members' run rates summed; undefined with no run. */
  expRate?: number;
  cards: CardSlot[];
}

export const ALONE_TITLE = "On their own";

/** States a member is out of its leader's party in (as the tile's chip has them). */
const APART = new Set<MemberStatus["state"]>(["separated", "walking", "unreachable"]);

const RANK_ORDER: Record<PartyRank, number> = { front: 0, mid: 1, back: 2 };

/** A rank as a tag says it. */
export const RANK_TAG: Record<PartyRank, string> = { front: "front rank", mid: "middle rank", back: "back rank" };

/** Where a member apart from its leader is, as the card says it. */
export function apartLine(m: MemberStatus, leader: string): string {
  const more = m.detail ? ` · ${m.detail}` : "";
  switch (m.state) {
    case "walking":
      return `walking to ${leader}${more}`;
    case "unreachable":
      return `can't reach ${leader}${more}`;
    default:
      return `separated${more}`;
  }
}

/** The tags of a party member's card: guarding, guarded, attacking last, rank. */
export function cardTags(p: PartyStatus, m: MemberStatus | undefined, id: string): CardTag[] {
  const tags: CardTag[] = [];
  if (m?.guarding) tags.push({ kind: "guard", text: `guards ${m.guarding}` });
  if (m?.guarded_by) tags.push({ kind: "guarded", text: `guarded by ${m.guarded_by}` });
  if (p.party.attack_last === id) tags.push({ kind: "last", text: "attacks last" });
  if (m?.rank) tags.push({ kind: "rank", text: RANK_TAG[m.rank] });
  return tags;
}

/**
 * Every character in a frame: a frame per party (the parties in the brain's order), its members
 * in rank order, front to back (the leader first among equals, those with no rank after them),
 * and the members apart from the leader last; then "On their own" for those in no party. A
 * member the gateway no longer lists is left out; a party with nobody listed is too. The cards'
 * `index` runs across the frames in the order they are drawn.
 */
export function commandGroups(
  sessions: SessionInfo[],
  parties: PartyStatus[],
  characters: Record<string, CharacterState | undefined>,
  names: Names,
  alerts: Record<string, CardAlert | null> = {},
): CommandGroup[] {
  const byId = new Map(sessions.map((s) => [s.id, s]));
  const placed = new Set<string>();
  const groups: CommandGroup[] = [];
  let index = 0;
  for (const p of parties) {
    const ids = [p.party.leader, ...p.party.followers].filter((id) => byId.has(id) && !placed.has(id));
    if (ids.length === 0) continue;
    ids.forEach((id) => placed.add(id));
    const leaderName = names[p.party.leader] ?? p.party.leader;
    const slots = ids.map((id, i) => {
      const m = p.members.find((x) => x.session === id);
      const leader = id === p.party.leader;
      return {
        order: i,
        slot: {
          id,
          info: byId.get(id)!,
          index: 0,
          leader,
          rank: m?.rank,
          apart: !leader && m && APART.has(m.state) ? apartLine(m, leaderName) : null,
          tags: cardTags(p, m, id),
        } satisfies CardSlot,
      };
    });
    slots.sort((a, b) => {
      const apart = Number(a.slot.apart !== null) - Number(b.slot.apart !== null);
      if (apart) return apart;
      const ra = a.slot.rank ? RANK_ORDER[a.slot.rank] : 3;
      const rb = b.slot.rank ? RANK_ORDER[b.slot.rank] : 3;
      return ra - rb || a.order - b.order;
    });
    const cards = slots.map(({ slot }) => ({ ...slot, index: index++ }));
    groups.push({
      key: p.party.id || p.party.leader,
      kind: "party",
      title: "Party",
      line: partyLine(p, cards, characters, names, alerts),
      expRate: groupExp(cards, characters),
      cards,
    });
  }
  const alone = sessions.filter((s) => !placed.has(s.id));
  if (alone.length > 0) {
    groups.push({
      key: "alone",
      kind: "alone",
      title: ALONE_TITLE,
      line: "",
      cards: alone.map((info) => ({ id: info.id, info, index: index++, leader: false, apart: null, tags: [] })),
    });
  }
  return groups;
}

/** The ids in the view's order: what `Alt+n` and `n:` count. */
export function commandOrder(groups: CommandGroup[]): string[] {
  return groups.flatMap((g) => g.cards.map((c) => c.id));
}

/** The members' run rates summed; undefined when none has a run. */
function groupExp(cards: CardSlot[], characters: Record<string, CharacterState | undefined>): number | undefined {
  const rates = cards.map((c) => expPerHour(characters[c.id])).filter((r): r is number => r !== undefined);
  return rates.length ? rates.reduce((a, b) => a + b, 0) : undefined;
}

/** Where a party is and what it does, from its leader: the loop, the Go to, or the room. */
function partyWhere(c: CharacterState | undefined): string {
  const bot = c?.bot;
  if (bot?.task) {
    const t = bot.task;
    return t.stops.length ? `${t.loop_name} · stop ${t.stop + 1} of ${t.stops.length}` : t.loop_name;
  }
  if (bot?.journey) return `going to ${bot.journey.name}`;
  return c?.room_title ?? "";
}

/**
 * A party's header: "Elsabet leads · Lava Cavern · both together", "Kasimir leads · Graveyard
 * loop · stop 3 of 9 · 4 of 5 together · Thorne separated · Kasimir disconnected". Who is
 * together counts the members with the party; a member apart, dead, hung up or disconnected
 * is named after it.
 */
export function partyLine(
  p: PartyStatus,
  cards: CardSlot[],
  characters: Record<string, CharacterState | undefined>,
  names: Names,
  alerts: Record<string, CardAlert | null> = {},
): string {
  const name = (id: string) => names[id] ?? id;
  const parts = [`${name(p.party.leader)} leads`];
  const where = partyWhere(characters[p.party.leader]);
  if (where) parts.push(where);
  const n = cards.length;
  const out: string[] = [];
  for (const c of cards) {
    const a = alerts[c.id];
    if (a && (a.kind === "dead" || a.kind === "hung_up" || a.kind === "disconnected")) out.push(`${name(c.id)} ${a.short}`);
    else if (c.apart !== null) out.push(`${name(c.id)} separated`);
  }
  const k = n - out.length;
  if (n > 1) parts.push(k === n ? (n === 2 ? "both together" : `all ${n} together`) : `${k} of ${n} together`);
  return [...parts, ...out].join(" · ");
}

// ---------------------------------------------------------------------------------------------
// Alerts

export type AlertKind = "dead" | "hung_up" | "disconnected" | "lost" | "low";

export interface CardAlert {
  kind: AlertKind;
  /** The tag on the card: "Died", "Hung up", "Connection lost", "Lost", "Under its flee line". */
  label: string;
  /** For the party's header: "dead", "hung up", "disconnected". */
  short: string;
  /** The narration: what happened, in the brain's own words where it said any. */
  text: string;
  /** The state token the card's edge and bar take. */
  token: string;
}

/** The brain's words when it is lost: "Lost in the dark: …", "Waiting: lost in the dark", "lost the
 * way: …", "no exit `n` twice: lost". Not "lost to confusion" or "was lost, sending it again". */
const LOST = /\blost (?:in the dark|the way)\b|: lost$/i;

/** Whether the bot stopped itself because the character was killed (`modes.rs`). */
const KILLED = "the character was killed";

/**
 * The alert a card shows, the worst first, or null: dead (dying, or the bot stopped for a
 * death), hung up (the bot hung up at its line), disconnected (the connection dropped or is
 * closed), lost (the brain says so, or the party has the member lost in the dark), under its
 * flee line (HP below `health.flee_below_hp`, when the page knows it, while Flee when low is on
 * and Boss is off: with fleeing off the line means nothing).
 */
export function cardAlert(
  info: Pick<SessionInfo, "state">,
  c: CharacterState | null | undefined,
  fleeLine?: number,
  member?: MemberStatus,
): CardAlert | null {
  const bot = c?.bot;
  const said = bot?.narration || undefined;
  const reason = bot?.reason ?? "";
  if (c?.hp !== undefined && c.hp < 0)
    return { kind: "dead", label: "Dying", short: "dying", text: said ?? "Dying", token: "--state-danger" };
  if (bot?.state === "stopped" && reason === KILLED)
    return { kind: "dead", label: "Died", short: "dead", text: said ?? "Killed", token: "--state-danger" };
  if (reason.startsWith("hung up"))
    return { kind: "hung_up", label: "Hung up", short: "hung up", text: said ?? `Hung up: ${reason}`, token: "--state-danger" };
  if (info.state === "lost")
    return {
      kind: "disconnected",
      label: "Connection lost",
      short: "disconnected",
      text: "Connection lost: reconnecting",
      token: "--state-danger",
    };
  if (info.state === "closed")
    return { kind: "disconnected", label: "Offline", short: "offline", text: "Offline", token: "--state-off" };
  if (info.state !== "realm") return null;
  if ((said && LOST.test(said)) || (member?.detail && LOST.test(member.detail)))
    return {
      kind: "lost",
      label: "Lost",
      short: "lost",
      text: said && LOST.test(said) ? said : `Lost: ${member!.detail}`,
      token: "--state-warning",
    };
  const fleeing = (bot?.flee_on ?? false) && !(bot?.boss_mode ?? false);
  if (fleeing && fleeLine !== undefined && fleeLine > 0 && c?.hp !== undefined && c.hp_max && c.hp * 100 < fleeLine * c.hp_max)
    return {
      kind: "low",
      label: `Under its flee line (${fleeLine}%)`,
      short: "low",
      text: said ?? `HP under ${fleeLine}%`,
      token: "--state-fleeing",
    };
  return null;
}

/** The setting that is the flee line, in a `settings` message's rows. */
export const FLEE_KEY = "health.flee_below_hp";

/** The flee line in force from a `settings` answer's rows; undefined when it is not there. */
export function fleeLineOf(rows: { key: string; value: unknown }[] | undefined): number | undefined {
  const v = rows?.find((r) => r.key === FLEE_KEY)?.value;
  return typeof v === "number" ? v : undefined;
}

// ---------------------------------------------------------------------------------------------
// A card's lines

/** The card's narration when it has no alert: an errand, the bot's line, or the connection. */
export function cardNarration(info: SessionInfo, c: CharacterState | null | undefined): string {
  if (info.state !== "realm") return doingWord(info, c);
  if (c?.errand) return c.errand;
  return narrationLine(c?.bot) ?? "Bot off: you play";
}

/** `6 m`, `1 h 50 m`, `14 h`, `3 d`. */
export function duration(minutes: number): string {
  const m = Math.max(1, Math.round(minutes));
  if (m < 60) return `${m} m`;
  const h = Math.floor(m / 60);
  if (h >= 48) return `${Math.round(h / 24)} d`;
  if (h >= 10) return `${h} h`;
  return m % 60 ? `${h} h ${m % 60} m` : `${h} h`;
}

/** Minutes to the next level at this run's pace; undefined when it is not known. */
export function minutesToLevel(c: CharacterState | null | undefined): number | undefined {
  const rate = expPerHour(c);
  if (c?.exp_next === undefined || c.exp_next <= 0 || !rate || rate <= 0) return undefined;
  return (c.exp_next / rate) * 60;
}

/** "L39 in 6 m": the next level at this pace; null when it is not known (no run, no exp yet). */
export function levelLine(c: CharacterState | null | undefined): string | null {
  const m = minutesToLevel(c);
  if (m === undefined) return null;
  return `${c?.level !== undefined ? `L${c.level + 1}` : "Next level"} in ${duration(m)}`;
}

// ---------------------------------------------------------------------------------------------
// The room

const KIND_WORDS: Record<NonNullable<MapRoomCard["kind"]>, string> = {
  lair: "a lair",
  shop: "a shop",
  trainer: "a trainer",
  bank: "a bank",
  arena: "an arena",
};

/** Monsters in the room, all names counted. */
export function monstersHere(here: RoomHere | undefined): number {
  return (here?.monsters ?? []).reduce((n, m) => n + m.count, 0);
}

/**
 * What kind of room it is in a few words, from what the brain knows: the room's card (its
 * kind, a lair's bosses, what spawns there) and who is in it. "a lair of the fire giant · 4
 * inside", "spawns orc, goblin · empty", "a shop". The card is used only when it is this room's.
 */
export function roomWords(card: MapRoomCard | undefined, here: RoomHere | undefined): string {
  const parts: string[] = [];
  if (card?.kind === "lair") {
    const bosses = card.lair?.bosses.length ? card.lair.bosses : (card.bosses ?? []).map((b) => b.name);
    parts.push(bosses.length ? `a lair of ${bosses.join(", ")}` : "a lair");
  } else if (card?.kind) parts.push(KIND_WORDS[card.kind]);
  else if (card?.spawns?.length) {
    const more = card.spawns.length > 3 ? ", …" : "";
    parts.push(`spawns ${card.spawns.slice(0, 3).join(", ")}${more}`);
  } else if (card) parts.push("no spawns");
  if (here) {
    const n = monstersHere(here);
    parts.push(n ? `${n} inside` : "nothing inside");
  }
  return parts.join(" · ");
}

/** How many rooms' cards the page keeps, across the characters; the oldest goes first. */
export const ROOM_CARDS_KEPT = 64;

/** The key a room's card is kept under: a room and a character (last, as an id may hold spaces). */
export function roomCardKey(session: string, map: number, room: number): string {
  return `${map} ${room} ${session}`;
}

/** The room cards with one more, kept by character and room, the oldest past `cap` dropped. */
export function keepRoomCard(
  cards: Record<string, MapRoomCard>,
  card: MapRoomCard,
  cap = ROOM_CARDS_KEPT,
): Record<string, MapRoomCard> {
  const key = roomCardKey(card.session, card.map, card.room);
  const { [key]: _, ...rest } = cards;
  const keys = Object.keys(rest);
  const over = keys.length + 1 - cap;
  for (let i = 0; i < over; i++) delete rest[keys[i]];
  return { ...rest, [key]: card };
}

/** The card of the room a character is in, when the page has it. */
export function roomCardAt(
  cards: Record<string, MapRoomCard>,
  session: string | undefined,
  at: { map?: number; room?: number } | undefined,
): MapRoomCard | undefined {
  if (!session || at?.map === undefined || at.room === undefined) return undefined;
  return cards[roomCardKey(session, at.map, at.room)];
}

// ---------------------------------------------------------------------------------------------
// The party's log

/** An event as the page keeps it, with when it arrived (`Date.now()`). */
export interface LogEvent extends ReaderEvent {
  at?: number;
}

export type LogKind = "kill" | "exp" | "taken" | "hit" | "cast" | "heal" | "loot" | "death" | "flee" | "notice" | "warning";

export interface LogChip {
  amount: number;
  /** The element's number (0 cold, 1 fire, 2 stone, 3 lightning, 5 water, 6 poison). */
  element?: number;
}

export interface LogEntry {
  /** The event's or the note's id: arrival order across the page. */
  id: number;
  at?: number;
  /** The member it is about; undefined for a strike that names no caster, in a party. */
  who?: string;
  kind: LogKind;
  text: string;
  chips: LogChip[];
}

/** What the log keeps of each event name; an event not here is left out. */
const KEEP: Record<string, LogKind> = {
  monster_death: "kill",
  exp_gain: "exp",
  you_killed: "death",
  other_dead: "death",
  drops_unconscious: "death",
  pvp_killed: "death",
  mon_hits_you: "taken",
  mon_hits_you_generic: "taken",
  spell_cast_on_you: "taken",
  shield_stings_you: "taken",
  took_damage: "taken",
  // The member's own blows, with their amounts (its round's damage; misses are left out).
  you_hit: "hit",
  opportunist_you: "hit",
  weave_you: "hit",
  spell_cast_you: "cast",
  you_cast_generic: "cast",
  spell_strike: "cast",
  picked_up_coins: "loot",
  got_coins: "loot",
  got_item: "loot",
  took_item: "loot",
  loot_you: "loot",
  loot_kept: "loot",
  loot_dropped: "loot",
  coins_drop: "loot",
};

/** Lines every member in the room sees alike: kept once, whoever's screen they came from. */
const ROOM_WIDE = new Set([
  "monster_death",
  "other_dead",
  "drops_unconscious",
  "pvp_killed",
  "loot_dropped",
  "coins_drop",
  "spell_strike",
]);

/** How close two members' copies of a room-wide line arrive. */
const SAME_LINE_MS = 2000;

/** Whether two copies' arrivals are close enough to be one line: both unknown counts as close. */
function sameMoment(a: number | undefined, b: number | undefined): boolean {
  if (a === undefined || b === undefined) return a === b;
  return Math.abs(a - b) <= SAME_LINE_MS;
}

function num(v: unknown): number | null {
  const n = typeof v === "number" ? v : typeof v === "string" ? Number.parseInt(v.trim(), 10) : NaN;
  return Number.isFinite(n) ? n : null;
}

/** The spell an event names: its `spell`, or the one spell that prints its text. */
export function spellOf(fields: Record<string, unknown>): string | undefined {
  if (typeof fields.spell === "string") return fields.spell;
  const list = fields.spells;
  return Array.isArray(list) && list.length === 1 && typeof list[0] === "string" ? list[0] : undefined;
}

/** The line without its amount (" for 7 damage!", ", healing 12 damage!"), which the chip
 * shows; a line that puts its amount another way is kept whole. */
export function withoutAmount(line: string, amount: number): string {
  return line
    .trim()
    .replace(new RegExp(`,? (?:for|causing|healing) ${amount} (?:damage|hit points?)!?$`), "")
    .trim();
}

/** What the log makes of one member's event: null when it is not kept. */
export function logEntryOf(e: LogEvent, who: string | undefined, elements: Map<string, number>): LogEntry | null {
  let kind = KEEP[e.name];
  if (!kind) return null;
  const f = e.fields;
  const dmg = num(f.dmg);
  const chips: LogChip[] = [];
  let text = e.line.trim();
  if (kind === "taken" || kind === "hit") {
    if (dmg === null) return null;
    chips.push({ amount: dmg });
    text = withoutAmount(text, dmg);
  } else if (kind === "cast") {
    const amount = num(f.amount);
    if (dmg !== null) {
      const spell = spellOf(f)?.toLowerCase();
      chips.push({ amount: dmg, element: spell ? elements.get(spell) : undefined });
      text = withoutAmount(text, dmg);
    } else if (amount !== null) {
      // A spell that does no damage prints its amount as `amount`: a heal (C-158).
      kind = "heal";
      chips.push({ amount });
      text = withoutAmount(text, amount);
    } else return null; // a cast with no number (a blessing): not the log's
  }
  if (!text) return null;
  return { id: e.id, at: e.at, who, kind, text, chips };
}

/** A notice's kind: a flee when it says one. */
function noteKind(n: DevNote): LogKind {
  if (/\bfle(?:e|d|eing)\b/i.test(n.text)) return "flee";
  return n.kind === "warning" ? "warning" : "notice";
}

/**
 * The party's log: the last lines that matter from every member, by arrival, newest last. Each
 * member's own lines (its blows and casts with their amounts, the blows it took, its heals, exp, loot and
 * death) and the brain's notices about it; a line the whole room sees (a monster's death, a
 * strike that names no caster, coins dropped) once, from whichever member's screen it came
 * first. A strike names its member only when the log has one member. An event the log does not
 * know is left out. At most `limit` entries.
 */
export function partyLog(
  members: { id: string; name: string }[],
  events: Record<string, readonly LogEvent[] | undefined>,
  notes: Record<string, readonly DevNote[] | undefined>,
  elements: Map<string, number> = new Map(),
  limit = 200,
): LogEntry[] {
  const all: { e: LogEntry; from: string; wide: string | null }[] = [];
  const solo = members.length === 1;
  for (const m of members) {
    for (const e of events[m.id] ?? []) {
      const strike = e.name === "spell_strike";
      const entry = logEntryOf(e, strike && !solo ? undefined : m.name, elements);
      if (entry) all.push({ e: entry, from: m.id, wide: ROOM_WIDE.has(e.name) ? `${e.name}\n${e.line.trim()}` : null });
    }
    for (const n of notes[m.id] ?? []) {
      if (n.kind === "brain") continue;
      all.push({ e: { id: n.id, at: n.at, who: m.name, kind: noteKind(n), text: n.text, chips: [] }, from: m.id, wide: null });
    }
  }
  all.sort((a, b) => a.e.id - b.e.id);
  const out: LogEntry[] = [];
  // Each room-wide line kept, by its text: a copy from another member close in time is that
  // line again and is absorbed, at most one copy per other member; a member's own repeat (two
  // rats dying in one round) is a line of its own.
  const kept = new Map<string, { from: string; at?: number; absorbed: Set<string> }[]>();
  for (const { e, from, wide } of all) {
    if (wide !== null) {
      const copies = kept.get(wide) ?? [];
      const same = copies.find((k) => k.from !== from && !k.absorbed.has(from) && sameMoment(k.at, e.at));
      if (same) {
        same.absorbed.add(from);
        continue;
      }
      copies.push({ from, at: e.at, absorbed: new Set() });
      kept.set(wide, copies);
    }
    out.push(e);
  }
  return out.slice(-limit);
}

/** `19:41:06`, local time. */
export function logClock(at: number | undefined): string {
  if (at === undefined) return "";
  const d = new Date(at);
  return [d.getHours(), d.getMinutes(), d.getSeconds()].map((n) => String(n).padStart(2, "0")).join(":");
}

// ---------------------------------------------------------------------------------------------
// Elements and attacks

/** The element marks, by the spell record's number (`ElementDamage`). */
export const ELEMENTS: Record<number, { name: string; mark: string; token: string }> = {
  0: { name: "cold", mark: "✳", token: "--element-cold" },
  1: { name: "fire", mark: "▲", token: "--element-fire" },
  2: { name: "stone", mark: "◆", token: "--element-stone" },
  3: { name: "lightning", mark: "ϟ", token: "--element-lightning" },
  5: { name: "water", mark: "≈", token: "--element-water" },
  6: { name: "poison", mark: "✚", token: "--element-poison" },
};

/**
 * Each spell's element, by name in lower case, from the combat numbers' attack rows: a cast or
 * a weapon's spell whose damage was all of one element. (A proc's row is `item: spell`; its
 * spell is named too.)
 */
export function elementsBySpell(stats: (CombatStats | undefined)[]): Map<string, number> {
  const out = new Map<string, number>();
  for (const s of stats) {
    for (const a of s?.attacks ?? []) {
      if (!a.name || a.elements.length !== 1) continue;
      const el = a.elements[0].element;
      const name = a.name.toLowerCase();
      out.set(name, el);
      const colon = name.indexOf(": ");
      if (a.kind === "proc" && colon >= 0) out.set(name.slice(colon + 2), el);
    }
  }
  return out;
}

export interface AttackLine {
  key: string;
  label: string;
  /** A few words on what it is: "area", "chain · 3.4 links", "single", "swing", "weapon spell". */
  note: string;
  /** Its damage, summed (what was seen). */
  damage: number;
  /** Of the character's damage, 0 to 1. */
  share: number;
  /** Its average per cast (a chain's links summed), per swing (misses among them) or per hit. */
  per: number;
  unit: "cast" | "swing" | "hit";
  /** An area spell's estimate across the room, marked as one; never in a total. */
  estimate?: number;
  /** Its damage by element, each a share of its own, 0 to 1. */
  elements: { element: number; share: number }[];
}

/** An attack row's damage: its lines' average times their count. A spell's average is of its
 * lines (a chain's every link), so it goes by `lines`; a blow's by its hits. */
export function attackDamage(a: AttackRow): number {
  const spell = a.kind === "cast" || a.kind === "proc";
  return (a.avg_tenths * (spell && a.lines > 0 ? a.lines : a.hits)) / 10;
}

/**
 * The character's attacks by share of its damage, most first, each with its average per cast
 * or swing (C-159's rows). An area spell's line is the first monster's amount: its estimate
 * across the room (average × the monsters there at each cast) is apart and marked.
 */
export function attackLines(combat: CombatStats | undefined): AttackLine[] {
  const rows = (combat?.attacks ?? []).filter((a) => a.hits > 0);
  const total = rows.reduce((n, a) => n + attackDamage(a), 0);
  return rows
    .map((a): AttackLine => {
      const damage = attackDamage(a);
      const spell = a.kind === "cast" || a.kind === "proc";
      const swing = a.kind === "swing" || a.kind === "backstab";
      const per = spell && a.casts > 0 ? damage / a.casts : swing && a.tries > 0 ? damage / a.tries : damage / a.hits;
      const unit = spell && a.casts > 0 ? "cast" : swing ? "swing" : "hit";
      let note: string = a.kind;
      let estimate: number | undefined;
      if (a.kind === "cast") {
        if (a.area_seen > 0 && a.casts > 0) {
          note = "area";
          estimate = ((a.avg_tenths / 10) * a.area_seen) / a.casts;
        } else if (a.casts > 0 && a.lines > a.casts) note = `chain · ${(a.lines / a.casts).toFixed(1)} links`;
        else note = "single";
      } else if (a.kind === "proc") note = "weapon spell";
      const elTotal = a.elements.reduce((n, e) => n + e.damage, 0);
      return {
        key: `${a.kind}:${a.name ?? ""}`,
        label: a.name ?? (a.kind === "swing" ? "attack" : a.kind),
        note,
        damage,
        share: total > 0 ? damage / total : 0,
        per,
        unit,
        estimate,
        elements: elTotal > 0 ? a.elements.map((e) => ({ element: e.element, share: e.damage / elTotal })) : [],
      };
    })
    .sort((a, b) => b.damage - a.damage);
}

/** The character's damage per round on average (C-050's `round` row); undefined without one. */
export function damagePerRound(combat: CombatStats | undefined): number | undefined {
  const r = combat?.round;
  return r && r.count > 0 ? r.avg_tenths / 10 : undefined;
}
