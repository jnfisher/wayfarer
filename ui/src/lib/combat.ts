// The Combat view's sums (C-173, docs/web-ui.md "Combat"): one character's damage as a row per
// source (the swing, the backstab, each spell, each weapon's or item's spell, the weave, the
// opening, the shield), its damage by element, what it took, and each monster it fought, from
// C-159's `CombatStats`. Plain TypeScript; the components only draw. What `lib/stats.ts` and
// `lib/combat-zoom.ts` already compute (the run, the time, the MegaMud table, the histograms,
// the party side by side) is used from there.

import type { AttackRow, CombatStats, DamageRow, ElementDamage, FoeRow, TakenRow } from "../proto";
import { attackDamage, ELEMENTS } from "./command";
import { foeLines, type FoeLine } from "./combat-zoom";
import type { FightsMessage } from "./damage";
import { MIN_SAMPLE } from "./stats";

// ---- sources ----

/** What a source is, in a word. */
export type Shape =
  | "swing"
  | "backstab"
  | "single"
  | "chain"
  | "area"
  | "weapon spell"
  | "weave"
  | "opening"
  | "shield";

/** One element of a row's damage: a chain's strikes, or a spell's parts. */
export interface Strike {
  element: number;
  damage: number;
  /** Of the row's damage, 0 to 1. */
  share: number;
  /** Its damage per cast of the row; absent without casts. */
  perCast?: number;
}

/** A row of the sources table. */
export interface SourceRow {
  key: string;
  /** As the brain names it: `swing`, `backstab`, `cast`, `proc`, `shield`, `opening`, `weave`. */
  kind: string;
  /** `swing`, `backstab`, the spell's name, `<item>: <spell>`. */
  label: string;
  shape: Shape;
  /** Its damage, what was seen: the hits' (a chain's: every link's). */
  damage: number;
  /** Of the character's damage, 0 to 1. */
  share: number;
  tries: number;
  hits: number;
  crits: number;
  /** Blows that missed, dodges among them. */
  misses: number;
  dodged: number;
  /** Blows the armour took all of. */
  glances: number;
  /** Casts resisted or failed; weaves resisted. */
  resists: number;
  /** Least, average and most of a line (a hit, a cast's line, a chain's link); absent with no
   * hit. */
  min?: number;
  avg?: number;
  max?: number;
  /** A spell's: its casts and its lines (a chain: one cast, a line a link). */
  casts?: number;
  lines?: number;
  /** A spell's damage per cast (a chain's links summed). */
  perCast?: number;
  /** Mana spent and damage per mana; absent when no mana was counted. */
  mana?: number;
  perMana?: number;
  /** An area spell's monsters in the room at a cast, on average, and its damage counted once
   * for each of them: an estimate, never in a total. */
  targets?: number;
  about?: number;
  /** A chain's strikes by element (a spell of several elements too); empty otherwise. */
  strikes: Strike[];
  /** Fewer than {@link MIN_SAMPLE} tries: too few to go by. */
  few: boolean;
}

/** An attack row's shape. */
export function shapeOf(a: AttackRow): Shape {
  switch (a.kind) {
    case "swing":
      return "swing";
    case "backstab":
      return "backstab";
    case "proc":
      return "weapon spell";
    case "shield":
      return "shield";
    default:
      if (a.area_seen > 0) return "area";
      if (a.casts > 0 && a.lines > a.casts) return "chain";
      return "single";
  }
}

function strikesOf(elements: ElementDamage[], damage: number, casts: number): Strike[] {
  const sum = elements.reduce((n, e) => n + e.damage, 0);
  const of = sum > 0 ? sum : damage;
  return [...elements]
    .sort((a, b) => b.damage - a.damage)
    .map((e) => ({
      element: e.element,
      damage: e.damage,
      share: of > 0 ? e.damage / of : 0,
      perCast: casts > 0 ? e.damage / casts : undefined,
    }));
}

function attackSource(a: AttackRow): Omit<SourceRow, "share"> {
  const shape = shapeOf(a);
  const damage = attackDamage(a);
  const spell = a.kind === "cast" || a.kind === "proc";
  const casts = spell ? a.casts : undefined;
  const row: Omit<SourceRow, "share"> = {
    key: `${a.kind}:${a.name ?? ""}`,
    kind: a.kind,
    label: a.name ?? a.kind,
    shape,
    damage,
    tries: a.tries,
    hits: a.hits,
    crits: a.crits,
    misses: a.misses,
    dodged: a.dodged,
    glances: a.glances,
    resists: a.resisted,
    strikes: [],
    few: a.tries < MIN_SAMPLE,
  };
  if (a.hits > 0) {
    row.min = a.min;
    row.avg = a.avg_tenths / 10;
    row.max = a.max;
  }
  if (spell) {
    row.casts = a.casts;
    row.lines = a.lines;
    if (a.casts > 0) row.perCast = damage / a.casts;
  }
  if (a.mana > 0) {
    row.mana = a.mana;
    row.perMana = a.per_mana_hundredths / 100;
  }
  if (shape === "area" && a.casts > 0) {
    row.targets = a.area_seen / a.casts;
    row.about = (a.avg_tenths / 10) * a.area_seen;
  }
  if (shape === "chain" || a.elements.length > 1) row.strikes = strikesOf(a.elements, damage, casts ?? 0);
  return row;
}

/** An opening's or a weave's row (Quicksilver 1.20): its count, and for a weave the resisted. */
function extraSource(r: DamageRow, resisted: number): Omit<SourceRow, "share"> {
  const shape: Shape = r.kind === "weave" ? "weave" : "opening";
  return {
    key: r.kind,
    kind: r.kind,
    label: r.kind,
    shape,
    damage: (r.avg_tenths / 10) * r.count,
    tries: r.count + resisted,
    hits: r.count,
    crits: 0,
    misses: 0,
    dodged: 0,
    glances: 0,
    resists: resisted,
    min: r.count > 0 ? r.min : undefined,
    avg: r.count > 0 ? r.avg_tenths / 10 : undefined,
    max: r.count > 0 ? r.max : undefined,
    strikes: [],
    few: r.count + resisted < MIN_SAMPLE,
  };
}

/** Every source of the character's damage as a row, the most damage first: the attacks tried
 * at all, and the openings and weaves. */
export function sourceRows(c: CombatStats | undefined): SourceRow[] {
  if (!c) return [];
  const rows = c.attacks.map(attackSource);
  for (const r of c.rows) {
    if (r.kind === "opening") rows.push(extraSource(r, 0));
    else if (r.kind === "weave") rows.push(extraSource(r, c.weaves_resisted));
  }
  const total = rows.reduce((n, r) => n + r.damage, 0);
  return rows
    .map((r) => ({ ...r, share: total > 0 ? r.damage / total : 0 }))
    .sort((a, b) => b.damage - a.damage || b.tries - a.tries);
}

/** The character's damage, every source's summed (what was seen; no estimate). */
export function totalDamage(rows: SourceRow[]): number {
  return rows.reduce((n, r) => n + r.damage, 0);
}

/** Damage per mana over the spells that counted mana; undefined with none. */
export function damagePerMana(rows: SourceRow[]): number | undefined {
  const spent = rows.filter((r) => r.mana !== undefined && r.mana > 0);
  const mana = spent.reduce((n, r) => n + (r.mana ?? 0), 0);
  return mana > 0 ? spent.reduce((n, r) => n + r.damage, 0) / mana : undefined;
}

// ---- elements ----

/** One element in the character's damage: a spell's element, blows (`physical`) or spells
 * and stings with none (`none`). */
export interface ElementTotal {
  key: string;
  /** The spell record's number; absent for physical and none. */
  element?: number;
  label: string;
  /** The theme's token for its colour. */
  token: string;
  mark: string;
  damage: number;
  /** Of the character's damage, 0 to 1. */
  share: number;
}

const PHYSICAL = new Set(["swing", "backstab", "opening"]);

/** The element's name, mark and token; an unknown number named as such. */
export function elementInfo(element: number): { name: string; mark: string; token: string } {
  return ELEMENTS[element] ?? { name: `element ${element}`, mark: "·", token: "--text-dim" };
}

/** The character's damage by element, most first: each spell element (the brain's totals),
 * then blows as `physical` and what is left (shields, weaves, spells with no element) as
 * `none`. Shares are of every source's damage. */
export function elementTotals(c: CombatStats | undefined, rows = sourceRows(c)): ElementTotal[] {
  if (!c) return [];
  const total = totalDamage(rows);
  const physical = rows.filter((r) => PHYSICAL.has(r.kind)).reduce((n, r) => n + r.damage, 0);
  const elemental = c.elements.reduce((n, e) => n + e.damage, 0);
  // Averages are in tenths, so the sources' sum can be off by a little from the brain's.
  const none = Math.max(0, total - physical - elemental);
  const of = Math.max(total, physical + elemental);
  const out: ElementTotal[] = c.elements.map((e) => {
    const info = elementInfo(e.element);
    return { key: `e${e.element}`, element: e.element, label: info.name, token: info.token, mark: info.mark, damage: e.damage, share: 0 };
  });
  if (physical > 0) out.push({ key: "physical", label: "physical", token: "--game-lightgray", mark: "⚔", damage: physical, share: 0 });
  if (none >= 1) out.push({ key: "none", label: "no element", token: "--line-strong", mark: "○", damage: none, share: 0 });
  return out
    .map((e) => ({ ...e, share: of > 0 ? e.damage / of : 0 }))
    .sort((a, b) => b.damage - a.damage);
}

/** Rounds of a monster below which its elements say nothing. */
export const FOE_ELEMENT_ROUNDS = 10;
/** An element under this share of the character's spell damage is too rare to judge by. */
export const FOE_ELEMENT_MIN_SHARE = 0.05;

/** How one element did against a monster: its share of the damage there over its share of
 * the character's spell damage everywhere. 1 is as usual; above hurt it more, below less. */
export interface FoeElement {
  element: number;
  name: string;
  token: string;
  ratio: number;
}

/** The elements that hurt a monster most and least, against the character's own mix, where
 * there is enough to say: the monster fought {@link FOE_ELEMENT_ROUNDS} rounds or more, and
 * two elements or more of the character's (each at least {@link FOE_ELEMENT_MIN_SHARE} of its
 * spell damage) to compare. */
export function foeElements(c: CombatStats, foe: FoeRow): { most?: FoeElement; least?: FoeElement } {
  if (foe.rounds < FOE_ELEMENT_ROUNDS) return {};
  const all = c.elements.reduce((n, e) => n + e.damage, 0);
  const here = foe.elements.reduce((n, e) => n + e.damage, 0);
  if (all <= 0 || here <= 0) return {};
  const used = c.elements.filter((e) => e.damage / all >= FOE_ELEMENT_MIN_SHARE);
  if (used.length < 2) return {};
  const ratios = used
    .map((e) => {
      const on = foe.elements.find((f) => f.element === e.element)?.damage ?? 0;
      const info = elementInfo(e.element);
      return { element: e.element, name: info.name, token: info.token, ratio: on / here / (e.damage / all) };
    })
    .sort((a, b) => b.ratio - a.ratio);
  return { most: ratios[0], least: ratios[ratios.length - 1] };
}

/** `stone 1.4×`, with "immune?" for an element that did next to nothing there. */
export function ratioText(r: FoeElement): string {
  return `${r.name} ${r.ratio.toFixed(1)}×${r.ratio < 0.05 ? " (immune?)" : ""}`;
}

// ---- taken ----

/** A kind of damage taken: blows, or a monster's spells of an element. */
export interface TakenKind {
  key: string;
  label: string;
  /** Blows, or spells that did damage. */
  count: number;
  damage: number;
  /** Of the damage taken, 0 to 1. */
  share: number;
  token: string;
}

/** What the character took by kind: blows (the hits'), then spells by element and spells with
 * none, the most first. */
export function takenKinds(t: TakenRow | undefined): TakenKind[] {
  if (!t) return [];
  const blows = (t.avg_tenths / 10) * t.hits;
  const out: Omit<TakenKind, "share">[] = [];
  if (t.blows > 0) out.push({ key: "blows", label: "blows", count: t.blows, damage: blows, token: "--game-lightgray" });
  let elemental = 0;
  for (const e of t.elements) {
    const info = elementInfo(e.element);
    elemental += e.damage;
    out.push({ key: `e${e.element}`, label: `${info.name} spells`, count: 0, damage: e.damage, token: info.token });
  }
  const plain = t.spell_damage - elemental;
  if (plain > 0 || (t.spell_hits > 0 && t.elements.length === 0)) {
    out.push({ key: "spells", label: t.elements.length ? "other spells" : "spells", count: 0, damage: Math.max(0, plain), token: "--line-strong" });
  }
  // The count of spells is known only in all: put it on the one spell line, if one.
  const spellLines = out.filter((k) => k.key !== "blows");
  if (spellLines.length === 1) spellLines[0].count = t.spell_hits;
  const total = out.reduce((n, k) => n + k.damage, 0);
  return out.map((k) => ({ ...k, share: total > 0 ? k.damage / total : 0 })).sort((a, b) => b.damage - a.damage);
}

/** A monster that hurt the character. */
export interface Attacker {
  name: string;
  taken: number;
  /** Of all the damage taken from monsters, 0 to 1. */
  share: number;
  blows: number;
  /** Its blows that hit, as a per cent; "" with no blow. */
  hitRate: string;
  /** Its damage a round of the character's fighting it; "" with no round. */
  perRound: string;
}

/** The monsters that hurt the character, the most damage first; those that never swung at
 * it left out. */
export function attackers(monsters: FoeRow[]): Attacker[] {
  const total = monsters.reduce((n, f) => n + f.taken, 0);
  return monsters
    .filter((f) => f.taken > 0 || f.blows > 0)
    .sort((a, b) => b.taken - a.taken || b.blows - a.blows)
    .map((f) => ({
      name: f.name,
      taken: f.taken,
      share: total > 0 ? f.taken / total : 0,
      blows: f.blows,
      hitRate: f.blows > 0 ? `${Math.round((f.hits * 100) / f.blows)}%` : "",
      perRound: f.rounds > 0 ? (f.taken / f.rounds).toFixed(1) : "",
    }));
}

// ---- monsters ----

/** How many fights each monster was in, from a `fights` answer: the one-round groups and the
 * longer fights' rows. `floor` when the answer lists only the newest of the longer fights, so
 * a count may be short. */
export function fightsByMonster(f: FightsMessage | undefined): { counts: Map<string, number>; floor: boolean } {
  const counts = new Map<string, number>();
  if (!f) return { counts, floor: false };
  const add = (held: string, n: number) => {
    for (const name of heldNames(held)) counts.set(name, (counts.get(name) ?? 0) + n);
  };
  for (const g of f.one_round) add(g.held, g.times);
  for (const r of f.longer_rows) add(r.held, 1);
  return { counts, floor: f.longer_rows.length < f.longer };
}

/** The names in what a room held: `3–4 magma worm, fire giant` → `magma worm`, `fire giant`. */
export function heldNames(held: string): string[] {
  return held
    .split(", ")
    .map((p) => p.replace(/^\d+(?:[–-]\d+)?\s+/, "").trim())
    .filter((p) => p.length > 0);
}

/** A row of the monsters table: the combat zoom's line, and more. */
export interface MonsterRow extends FoeLine {
  /** Fights it was in, `12`, `12+` when the count may be short; "" unknown. */
  fights: string;
  dealt: number;
  taken: number;
  /** The character's damage to it by element. */
  elements: Strike[];
  most?: FoeElement;
  least?: FoeElement;
}

/** Each monster fought, the most rounds first, with its fights (from the fights record over the
 * same window, when there is one), what it took and dealt, and its elements. */
export function monsterRows(c: CombatStats | undefined, f?: FightsMessage): MonsterRow[] {
  if (!c) return [];
  const byName = new Map(c.monsters.map((m) => [m.name, m]));
  const fights = f ? fightsByMonster(f) : undefined;
  return foeLines(c.monsters).map((line) => {
    const foe = byName.get(line.name)!;
    const n = fights?.counts.get(line.name);
    return {
      ...line,
      fights: fights ? `${n ?? 0}${fights.floor ? "+" : ""}` : "",
      dealt: foe.dealt,
      taken: foe.taken,
      elements: strikesOf(foe.elements, foe.dealt, 0),
      ...foeElements(c, foe),
    };
  });
}

// ---- headline ----

/** The numbers across the top. */
export interface Headline {
  /** Damage a round (the round row's average); its rounds. */
  perRound?: number;
  rounds: number;
  total: number;
  /** The share of the damage from spells (casts, weapon spells, weaves), 0 to 1. */
  spellShare: number;
  /** Damage per mana over the spells that counted mana. */
  perMana?: number;
  casts: number;
  /** Failed or resisted of the casts tried, 0 to 1; undefined with none tried. */
  castMiss?: number;
  kills: number;
  spellKills: number;
  taken: number;
}

export function headline(c: CombatStats | undefined, rows = sourceRows(c)): Headline {
  const total = totalDamage(rows);
  const spells = rows.filter((r) => r.kind === "cast" || r.kind === "proc" || r.kind === "weave");
  const casts = rows.filter((r) => r.kind === "cast").reduce((n, r) => n + (r.casts ?? 0), 0);
  const tried = casts + (c?.cast_misses ?? 0);
  return {
    perRound: c?.round && c.round.count > 0 ? c.round.avg_tenths / 10 : undefined,
    rounds: c?.round?.count ?? 0,
    total,
    spellShare: total > 0 ? spells.reduce((n, r) => n + r.damage, 0) / total : 0,
    perMana: damagePerMana(rows),
    casts,
    castMiss: tried > 0 ? (c?.cast_misses ?? 0) / tried : undefined,
    kills: c?.kills ?? 0,
    spellKills: c?.spell_kills ?? 0,
    taken: (c?.monsters ?? []).reduce((n, f) => n + f.taken, 0),
  };
}

/** The words for an area spell's estimate, for a tooltip. */
export const AREA_TITLE =
  "About: an area spell's line shows the first monster's amount only; this counts it once for every monster in the room at each cast. An estimate, in no total";
