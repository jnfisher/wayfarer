// Reader (C-169, docs/web-ui.md "Reader"): a pane's game drawn as a page from the parser's
// events, in order, one row a line. This file turns events into row descriptions; Reader.svelte
// draws them. An event this file has no drawing for is a row of its line's plain text in the
// game's colours, so the parser can grow without this file: nothing the game sent is dropped
// or reordered. The terminal underneath is what the game really sent.

import type { RoomHere } from "../proto";

/** What Reader needs of an event: the wire's `event` (the dev panel keeps them, with an id). */
export interface ReaderEvent {
  /** Unique within the page (the dev panel's arrival order): the row's key. */
  id: number;
  seq: number;
  line_no: number;
  name: string;
  cat: string;
  fields: Record<string, unknown>;
  line: string;
  /** `[offset, SGR parameters]`, offsets in UTF-16 units of `line`. */
  colours?: [number, string][];
}

/** A stretch of a line in one colour: the name of a theme's game colour (`yellow`, the
 * `--game-yellow` token), or null for the default text colour. */
export interface Span {
  text: string;
  colour: GameColour | null;
}

export type GameColour =
  | "black"
  | "red"
  | "green"
  | "brown"
  | "blue"
  | "magenta"
  | "cyan"
  | "lightgray"
  | "darkgray"
  | "lightred"
  | "lightgreen"
  | "yellow"
  | "lightblue"
  | "lightmagenta"
  | "lightcyan"
  | "white";

const NORMAL: GameColour[] = ["black", "red", "green", "brown", "blue", "magenta", "cyan", "lightgray"];
const BRIGHT: GameColour[] = [
  "darkgray",
  "lightred",
  "lightgreen",
  "yellow",
  "lightblue",
  "lightmagenta",
  "lightcyan",
  "white",
];

/** Who took a blow: the character, a monster, or another player. Its amount is drawn in that
 * one's colour. */
export type Took = "you" | "foe" | "player";

export interface Chip {
  name: string;
  count?: number;
  hostile?: boolean;
  boss?: boolean;
  player?: boolean;
}

export type Row =
  | {
      kind: "room";
      key: number;
      title: string;
      /** The long description, its lines joined. */
      desc: string;
      /** "The room is dimly lit", "You notice torch here.", and the like, as the game says. */
      notes: string[];
      here: Chip[];
      exits: string[];
      /** Who is here comes from the brain's room (C-164): the newest card only. */
      live: boolean;
    }
  | {
      kind: "blow";
      key: number;
      /** The line without its amount ("You fire a magic missile at giant rat"), in colour. */
      spans: Span[];
      /** Null for a miss, a dodge or a blow that glanced. */
      amount: number | null;
      took: Took;
      /** A spell's (or a damage shield's) amount, marked. */
      spell: boolean;
      miss: boolean;
    }
  | { kind: "talk"; key: number; who: string; how: string; msg: string; colour: GameColour | null }
  | { kind: "command"; key: number; text: string }
  | { kind: "divider"; key: number; text: string }
  | { kind: "note"; key: number; tone: "death" | "exp" | "loot"; spans: Span[] }
  | { kind: "screen"; key: number; text: string }
  | { kind: "text"; key: number; spans: Span[] };

/** The colour in force, carried from line to line as the terminal carries it. */
interface Pen {
  fg: number | null;
  bold: boolean;
}

function apply(pen: Pen, params: string): void {
  const codes = params === "" ? [0] : params.split(";").map((p) => (p === "" ? 0 : Number(p)));
  for (const c of codes) {
    if (c === 0) {
      pen.fg = null;
      pen.bold = false;
    } else if (c === 1) pen.bold = true;
    else if (c === 22) pen.bold = false;
    else if (c >= 30 && c <= 37) pen.fg = c - 30;
    else if (c === 39) pen.fg = null;
    else if (c >= 90 && c <= 97) {
      pen.fg = c - 90;
      pen.bold = true;
    }
  }
}

/** The colour a pen draws in: bold makes the bright eight, as on the VGA screen. */
function colourOf(pen: Pen): GameColour | null {
  if (pen.fg === null) return pen.bold ? "white" : null;
  return (pen.bold ? BRIGHT : NORMAL)[pen.fg];
}

/** A line cut where its colours change; `pen` comes in as the last line left it and goes out
 * as this one leaves it. */
export function spansOf(line: string, colours: [number, string][] | undefined, pen: Pen): Span[] {
  const out: Span[] = [];
  let at = 0;
  let colour = colourOf(pen);
  const push = (to: number) => {
    if (to <= at) return;
    const text = line.slice(at, to);
    const last = out[out.length - 1];
    if (last && last.colour === colour) last.text += text;
    else out.push({ text, colour });
    at = to;
  };
  for (const [offset, params] of colours ?? []) {
    push(Math.min(offset, line.length));
    apply(pen, params);
    colour = colourOf(pen);
  }
  push(line.length);
  return out;
}

/** The first colour of a line's spans that is not the default, for a whole-row colour. */
function mainColour(spans: Span[]): GameColour | null {
  return spans.find((s) => s.text.trim() && s.colour)?.colour ?? null;
}

function text(f: Record<string, unknown>, k: string): string | undefined {
  const v = f[k];
  return typeof v === "string" ? v : typeof v === "number" ? String(v) : undefined;
}

function amountOf(f: Record<string, unknown>): number | null {
  const v = text(f, "dmg");
  if (v === undefined) return null;
  const n = Number.parseInt(v.trim(), 10);
  return Number.isFinite(n) ? n : null;
}

/** The spans without the amount: " for 7 damage" (and the "!" after it) goes; a line that puts
 * its amount another way keeps its words, the amount still drawn on the right. */
function withoutAmount(spans: Span[], amount: number): Span[] {
  const whole = spans.map((s) => s.text).join("");
  const m = new RegExp(`,? (?:for|causing) ${amount} damage!?\\s*$`).exec(whole);
  if (!m) return spans;
  let keep = m.index;
  const out: Span[] = [];
  for (const s of spans) {
    if (keep <= 0) break;
    const t = s.text.slice(0, keep);
    out.push({ ...s, text: t });
    keep -= t.length;
  }
  return out;
}

/** Events the player's own blows and spells name: a monster took the amount. */
const BLOW_FOE = new Set(["you_hit", "spell_strike", "shield_hit", "shield_room"]);
/** The character took the amount. */
const BLOW_YOU = new Set(["mon_hits_you", "mon_hits_you_generic", "spell_cast_on_you", "shield_stings_you", "took_damage"]);
/** Misses, dodges and glances. */
const MISS = new Set([
  "you_miss",
  "you_dodged",
  "you_glance",
  "other_miss",
  "other_dodged",
  "other_glance",
  "mon_miss_you",
  "mon_miss_other",
  "mon_miss_builtin",
  "mon_dodge_you",
  "mon_dodge_other",
  "mon_dodge_builtin",
  "mon_deflect_you",
  "mon_deflect_other",
  "mon_deflect_builtin",
]);
const SPELLS = new Set([
  "spell_strike",
  "spell_cast_you",
  "spell_cast_on_you",
  "spell_cast_room",
  "you_cast_generic",
  "cast_on_you_generic",
  "cast_other_generic",
  "shield_hit",
  "shield_room",
  "shield_stings_you",
]);
const DEATH = new Set([
  "you_killed",
  "monster_death",
  "other_dead",
  "drops_unconscious",
  "pvp_killed",
  "lives_left",
  "no_lives",
  "mortally_wounded",
  "life_ebbing",
]);
const EXP = new Set(["exp_gain"]);
const LOOT = new Set([
  "picked_up_coins",
  "got_coins",
  "got_item",
  "took_item",
  "loot_you",
  "loot_dropped",
  "loot_kept",
  "coins_drop",
]);

/** Who took a blow that names its target: a player when the room or the party names them. */
function tookBy(target: string | undefined, players: Set<string>): Took {
  if (!target) return "foe";
  const first = target.trim().split(/\s+/)[0]?.toLowerCase() ?? "";
  return players.has(first) ? "player" : "foe";
}

/** A blow, or null when the event is no blow. */
function blowOf(e: ReaderEvent, spans: Span[], players: Set<string>): Omit<Extract<Row, { kind: "blow" }>, "key" | "kind"> | null {
  const f = e.fields;
  const spell = SPELLS.has(e.name);
  if (MISS.has(e.name)) return { spans, amount: null, took: "foe", spell, miss: true };
  const amount = amountOf(f);
  if (amount === null) return null;
  let took: Took;
  if (BLOW_YOU.has(e.name) || e.name === "cast_on_you_generic") took = "you";
  else if (BLOW_FOE.has(e.name)) took = "foe";
  else if (e.name === "mon_hits_other") took = "player"; // a monster's blow is on a player
  else if (["spell_cast_you", "spell_cast_room", "other_hits", "you_cast_generic", "cast_other_generic"].includes(e.name))
    took = tookBy(text(f, "target"), players);
  else return null;
  return { spans: withoutAmount(spans, amount), amount, took, spell, miss: false };
}

/** How a line of talk was said, for those whose line has no verb of its own. */
const TALK_VERB: Record<string, string> = {
  says: "says",
  says_to_you: "says to you",
  telepath: "telepaths",
  broadcast: "broadcasts",
  yell: "yells",
  gods_tell: "tell you",
};

/** A line of talk: a `comms` event that names who spoke and what. */
function talkOf(e: ReaderEvent, colour: GameColour | null): Omit<Extract<Row, { kind: "talk" }>, "key" | "kind"> | null {
  if (e.cat !== "comms") return null;
  const msg = text(e.fields, "msg");
  if (msg === undefined) return null;
  const who = text(e.fields, "who") ?? text(e.fields, "mon") ?? (e.name === "you_say" ? "You" : undefined);
  if (!who) return null;
  const how = text(e.fields, "chan") ?? text(e.fields, "verb") ?? TALK_VERB[e.name] ?? e.name.replace(/_/g, " ");
  return { who: who.trim(), how: how.trim(), msg, colour };
}

function splitList(v: string | undefined): string[] {
  return (v ?? "")
    .replace(/\.\s*$/, "")
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
}

/** Who is here as chips: from the brain's room for the newest card (hostile ones marked), else
 * the names the line gave. */
function hereChips(names: string[], here: RoomHere | undefined): Chip[] {
  if (!here) return names.map((name) => ({ name }));
  return [
    ...(here.players ?? []).map((p) => ({ name: p.name, player: true })),
    ...(here.monsters ?? []).map((m) => ({
      name: m.name,
      count: m.count > 1 ? m.count : undefined,
      hostile: m.hostile || undefined,
      boss: m.boss || undefined,
    })),
  ];
}

export interface ReaderContext {
  /** The brain's room (C-164), for the newest room card when its title is `title`. */
  here?: RoomHere;
  /** The room the brain has the character in (`room_title`). */
  title?: string;
  /** First names of players (the room's, the party's), lower case: a blow on one is a
   * player's. */
  players?: Iterable<string>;
}

/** The rows for `events`, in order. */
export function toRows(events: readonly ReaderEvent[], ctx: ReaderContext = {}): Row[] {
  return new RowCache().build(events, ctx);
}

type RoomRow = Extract<Row, { kind: "room" }>;

/**
 * Reader's rows, kept between redraws: a build reads only the events that came since the last,
 * and every row it did not change is the same object as before, so a keyed `{#each}` touches
 * only the new rows and the room card still filling. Events the page dropped from the front
 * take their rows with them; a list that is not the last one grown (cleared, replaced) is read
 * afresh. A blow's taker is decided as its event is read, with the players known then.
 */
export class RowCache {
  private rows: Row[] = [];
  /** The id of the last event read; 0 before any. */
  private lastId = 0;
  private pen: Pen = { fg: null, bold: false };
  /** The room card being filled, open from its title until its exits, by key. */
  private room: number | null = null;
  /** The newest room card and the names its line gave. */
  private lastRoom: number | null = null;
  private roomNames: string[] = [];
  /** The newest card as the brain's room draws it, kept while nothing it is drawn from changes. */
  private live: { from: RoomRow; here: RoomHere; row: RoomRow } | null = null;
  private out: Row[] = [];

  build(events: readonly ReaderEvent[], ctx: ReaderContext = {}): Row[] {
    const players = new Set([...(ctx.players ?? [])].map((p) => p.toLowerCase()));
    for (const p of ctx.here?.players ?? []) players.add(p.name.toLowerCase());

    const newest = events.length ? events[events.length - 1].id : 0;
    // Ids only grow: an older newest is a list cleared or replaced.
    if (newest < this.lastId) this.reset();
    // Rows whose events the page dropped go.
    const first = events.length ? events[0].id : Infinity;
    let drop = 0;
    while (drop < this.rows.length && this.rows[drop].key < first) drop++;
    if (drop) {
      this.rows = this.rows.slice(drop);
      if (this.room !== null && this.room < first) this.room = null;
      if (this.lastRoom !== null && this.lastRoom < first) this.lastRoom = null;
    }
    // The events since the last build.
    let from = events.length;
    while (from > 0 && events[from - 1].id > this.lastId) from--;
    if (from < events.length || drop) {
      if (from < events.length) this.rows = this.rows.slice();
      for (let i = from; i < events.length; i++) this.read(events[i], players);
      this.lastId = newest;
    }

    // The newest room is where the character is: who is here from the brain, hostile marked.
    const last = this.lastRoom === null ? undefined : this.find(this.lastRoom);
    let live: RoomRow | null = null;
    if (last && ctx.here && ctx.title === last.title) {
      if (this.live?.from === last && this.live.here === ctx.here) live = this.live.row;
      else {
        live = { ...last, here: hereChips(this.roomNames, ctx.here), live: true };
        this.live = { from: last, here: ctx.here, row: live };
      }
    } else this.live = null;

    const before = this.out;
    const out = live && last ? this.rows.map((r) => (r === last ? live : r)) : this.rows;
    // The same rows give the same list, so nothing downstream redraws.
    if (out.length === before.length && out.every((r, i) => r === before[i])) return before;
    this.out = out;
    return out;
  }

  private reset(): void {
    this.rows = [];
    this.lastId = 0;
    this.pen = { fg: null, bold: false };
    this.room = null;
    this.lastRoom = null;
    this.roomNames = [];
    this.live = null;
    this.out = [];
  }

  /** The row with `key`, looked for from the newest (the room filling is nearly always last). */
  private find(key: number): RoomRow | undefined {
    for (let i = this.rows.length - 1; i >= 0; i--) {
      const r = this.rows[i];
      if (r.key === key) return r.kind === "room" ? r : undefined;
      if (r.key < key) break;
    }
    return undefined;
  }

  /** The room card with `key` changed: a new object in its place, so it is drawn again. */
  private change(key: number, edit: (r: RoomRow) => RoomRow): void {
    for (let i = this.rows.length - 1; i >= 0; i--) {
      const r = this.rows[i];
      if (r.key === key && r.kind === "room") {
        this.rows[i] = edit(r);
        return;
      }
      if (r.key < key) return;
    }
  }

  private read(e: ReaderEvent, players: Set<string>): void {
    const rows = this.rows;
    const key = e.id;
    if (e.name === "prompt") return; // the header shows it
    if (e.name === "echo") {
      rows.push({ kind: "command", key, text: text(e.fields, "cmd") ?? e.line.trim() });
      return;
    }
    if (e.name === "screen") {
      this.room = null;
      rows.push({ kind: "screen", key, text: "A full-screen display: it is in Terminal" });
      return;
    }
    const spans = spansOf(e.line, e.colours, this.pen);

    // The room: its title opens a card the lines after it fill.
    if (e.name === "room_title") {
      rows.push({
        kind: "room",
        key,
        title: text(e.fields, "name") ?? e.line,
        desc: "",
        notes: [],
        here: [],
        exits: [],
        live: false,
      });
      this.room = key;
      this.lastRoom = key;
      this.roomNames = [];
      return;
    }
    if (this.room !== null) {
      const room = this.room;
      if (e.name === "room_desc") {
        const line = e.line.trim();
        this.change(room, (r) => ({ ...r, desc: r.desc ? `${r.desc} ${line}` : line }));
        return;
      }
      if (e.name === "room_also_here") {
        const names = splitList(text(e.fields, "who"));
        this.roomNames = names; // the card filling is the newest
        this.change(room, (r) => ({ ...r, here: hereChips(names, undefined) }));
        return;
      }
      if (e.name === "room_items" || e.name === "room_light" || e.name === "room_dark") {
        const line = e.line.trim();
        this.change(room, (r) => ({ ...r, notes: [...r.notes, line] }));
        return;
      }
      if (e.name === "room_exits") {
        const exits = splitList(text(e.fields, "exits"));
        this.change(room, (r) => ({ ...r, exits }));
        this.room = null;
        return;
      }
      this.room = null;
    }

    if (e.name === "combat_engaged") {
      rows.push({ kind: "divider", key, text: "Combat engaged" });
      return;
    }
    if (e.name === "combat_off") {
      rows.push({ kind: "divider", key, text: "Combat off" });
      return;
    }
    const blow = blowOf(e, spans, players);
    if (blow) {
      rows.push({ kind: "blow", key, ...blow });
      return;
    }
    const talk = talkOf(e, mainColour(spans));
    if (talk) {
      rows.push({ kind: "talk", key, ...talk });
      return;
    }
    if (DEATH.has(e.name)) rows.push({ kind: "note", key, tone: "death", spans });
    else if (EXP.has(e.name)) rows.push({ kind: "note", key, tone: "exp", spans });
    else if (LOOT.has(e.name)) rows.push({ kind: "note", key, tone: "loot", spans });
    else rows.push({ kind: "text", key, spans });
  }
}

/**
 * What changes when a session's events do: the id of its newest event (ids only grow, and the
 * page drops old events only as it adds new ones), 0 for none. The Play view's tick says some
 * session's events changed; a pane redraws Reader only when this says its own did.
 */
export function eventsVersion(events: readonly ReaderEvent[] | undefined): number {
  return events?.length ? events[events.length - 1].id : 0;
}

/**
 * Why Reader gives way to the terminal now, or null when it need not: keys mode, or a
 * full-screen display (the game cleared the screen or placed the cursor: a `screen` event)
 * with no prompt since, which says the pane scrolls again.
 */
export function readerPause(events: readonly ReaderEvent[], keys: boolean): "keys" | "full-screen" | null {
  if (keys) return "keys";
  for (let i = events.length - 1; i >= 0; i--) {
    const n = events[i].name;
    if (n === "prompt") return null;
    if (n === "screen") return "full-screen";
  }
  return null;
}

/** What Reader says over the terminal while paused. */
export function pauseText(why: "keys" | "full-screen"): string {
  return why === "keys" ? "Reader paused: keys mode" : "Reader paused: full-screen";
}

// The switch, kept per character in this browser.

export type PaneView = "terminal" | "reader";
export const READER_KEY = "wayfarer.reader";

/** Each character's choice; a character not kept shows Terminal. */
export function loadViews(storage: Pick<Storage, "getItem"> | undefined): Record<string, PaneView> {
  try {
    const raw = storage?.getItem(READER_KEY);
    if (!raw) return {};
    const v: unknown = JSON.parse(raw);
    if (!v || typeof v !== "object" || Array.isArray(v)) return {};
    const out: Record<string, PaneView> = {};
    for (const [id, view] of Object.entries(v)) {
      if (view === "reader" || view === "terminal") out[id] = view;
    }
    return out;
  } catch {
    return {};
  }
}

export function saveViews(storage: Pick<Storage, "setItem"> | undefined, views: Record<string, PaneView>): void {
  try {
    storage?.setItem(READER_KEY, JSON.stringify(views));
  } catch {
    // Full or blocked: the choice holds until a reload.
  }
}
