// The Damage view's sums (C-172, docs/web-ui.md "Damage"): the party's damage per round by
// member and source, damage per round over time, rounds to clear a room, where the time goes,
// and the fights, from the brain's `fights` answer (C-160) and each member's `time` (`stats`).
// Plain TypeScript; the components only draw.
//
// Many fights end in one round, so the view counts per round; per second is the same number
// divided by the round's length, which the brain sends (`round_ms`).

import type { FightGroup, FightOpener, FightRow, FightStats, MemberDamage, RoundsBin, SourceDamage, TimeSpent, ToClient } from "../proto";
import { duration } from "./command";

export type FightsMessage = Extract<ToClient, { type: "fights" }>;

/** Where App keeps a `fights` answer: by the session asked for, and whether for its party. */
export function fightsKey(session: string, party: boolean | undefined): string {
  return `${party ? "party" : "one"} ${session}`;
}

/** Which fights: the one going on (or the last), the last ten minutes, the run. */
export type When = "fight" | "ten" | "run";
export const WHENS: { when: When; label: string; title: string }[] = [
  { when: "fight", label: "This fight", title: "The fight going on, or the last one over" },
  { when: "ten", label: "Last 10 min", title: "The fights that started in the last ten minutes" },
  { when: "run", label: "This run", title: "The fights since the run started (every fight kept, with no run)" },
];
export const TEN_MINUTES_MS = 10 * 60_000;

export type Units = "round" | "second";
export const UNITS: { units: Units; label: string; title: string }[] = [
  { units: "second", label: "per second", title: "Damage per second of fighting: per round over the round's length" },
  { units: "round", label: "per round", title: "Damage per round: most fights here last one or two" },
];

/** The game's round when the brain does not say (`kb/combat.md` "The round"). */
export const ROUND_MS = 5000;

/** `per round` as the unit chosen: per second divides by the round's length. */
export function inUnits(perRound: number, units: Units, roundMs = ROUND_MS): number {
  return units === "round" ? perRound : (perRound * 1000) / (roundMs > 0 ? roundMs : ROUND_MS);
}

/** `rd` or `s`. */
export function unitShort(units: Units): string {
  return units === "round" ? "rd" : "s";
}

/** What the brain's answer to a request should be asked with: the party or one member, and
 * the window's start (RFC 3339, absent for every fight kept). "This fight" asks for the last
 * ten minutes: its meter is the fight going on or the last, the rest of the view those ten. */
export function fightsQuery(
  when: When,
  now: number,
  runStarts: (string | undefined)[],
): { since?: string } {
  if (when !== "run") return { since: new Date(now - TEN_MINUTES_MS).toISOString().replace(/\.\d{3}Z$/, "Z") };
  const starts = runStarts.filter((s): s is string => !!s).sort();
  return starts.length ? { since: starts[0] } : {};
}

// ---- sources ----

/** A meter's kinds of source (`docs/plan/12-combat-numbers.md` "The model"). */
export type SourceKind = "swings" | "single" | "area" | "proc" | "weave" | "shield";

export const SOURCE_KINDS: { kind: SourceKind; label: string; token: string; title: string }[] = [
  { kind: "area", label: "area spells", token: "--state-warning", title: "Spells that hit the whole room" },
  { kind: "single", label: "single spells", token: "--state-mana", title: "Spells at one monster: casts and chains" },
  { kind: "proc", label: "weapon and item spells", token: "--state-good", title: "Spells a weapon or an item casts on a hit" },
  { kind: "swings", label: "swings", token: "--game-lightgray", title: "Blows: swings, backstabs and openings" },
  { kind: "weave", label: "weaves", token: "--game-lightmagenta", title: "Weaves (Quicksilver 1.20)" },
  { kind: "shield", label: "shields", token: "--info", title: "A damage shield answering a blow" },
];

/** Which kind a source is: a cast with an area estimate is an area spell's. */
export function sourceKind(s: SourceDamage): SourceKind {
  switch (s.kind) {
    case "cast":
      return s.about !== undefined ? "area" : "single";
    case "proc":
      return "proc";
    case "weave":
      return "weave";
    case "shield":
      return "shield";
    default:
      return "swings";
  }
}

// ---- the party meter ----

export interface MeterSegment {
  kind: SourceKind;
  damage: number;
  /** Of the member's damage. */
  share: number;
}

export interface MeterRow {
  member: string;
  name: string;
  damage: number;
  /** Damage per unit, over the rounds the party fought. */
  per: number;
  /** Of the party's damage. */
  share: number;
  /** Of the top member's damage: the bar's length. */
  width: number;
  /** Damage taken per unit. */
  taken: number;
  segments: MeterSegment[];
  /** With area spells' unseen damage estimated (per unit); absent with no area spell. */
  about?: number;
}

export interface Meter {
  rows: MeterRow[];
  /** The party's damage per unit. */
  total: number;
  /** With area spells' unseen damage estimated (per unit); absent with no area spell. */
  about?: number;
  rounds: number;
  /** The kinds any member did damage with, in the legend's order. */
  kinds: SourceKind[];
}

/** The meter from the members' damage over `rounds` rounds (the party's: each fight once). */
export function meter(
  members: MemberDamage[],
  rounds: number,
  units: Units,
  roundMs: number,
  names: Record<string, string>,
): Meter {
  const per = (n: number) => (rounds > 0 ? inUnits(n / rounds, units, roundMs) : 0);
  const party = members.reduce((sum, m) => sum + m.damage, 0);
  const top = Math.max(0, ...members.map((m) => m.damage));
  const used = new Set<SourceKind>();
  let aboutParty: number | undefined;
  const rows = [...members]
    .sort((a, b) => b.damage - a.damage)
    .map((m) => {
      const by = new Map<SourceKind, number>();
      let about: number | undefined;
      for (const s of m.sources) {
        const k = sourceKind(s);
        if (s.damage > 0) used.add(k);
        by.set(k, (by.get(k) ?? 0) + s.damage);
        if (s.about !== undefined) about = (about ?? 0) + (s.about - s.damage);
      }
      const segments = SOURCE_KINDS.filter((k) => (by.get(k.kind) ?? 0) > 0).map((k) => ({
        kind: k.kind,
        damage: by.get(k.kind) ?? 0,
        share: m.damage > 0 ? (by.get(k.kind) ?? 0) / m.damage : 0,
      }));
      if (about !== undefined) aboutParty = (aboutParty ?? 0) + about;
      return {
        member: m.member,
        name: names[m.member] ?? m.member,
        damage: m.damage,
        per: per(m.damage),
        share: party > 0 ? m.damage / party : 0,
        width: top > 0 ? m.damage / top : 0,
        taken: per(m.taken),
        segments,
        about: about !== undefined ? per(m.damage + about) : undefined,
      };
    });
  return {
    rows,
    total: per(party),
    about: aboutParty !== undefined ? per(party + aboutParty) : undefined,
    rounds,
    kinds: SOURCE_KINDS.map((k) => k.kind).filter((k) => used.has(k)),
  };
}

/** The meter's fights: for "This fight" the one going on, else the last over; for the rest
 * every fight in the window. */
export function meterInput(f: FightsMessage, when: When): { members: MemberDamage[]; rounds: number; fight?: FightRow } {
  if (when === "fight") {
    const fight = f.under_way?.[0] ?? f.last;
    return { members: fight?.members ?? [], rounds: fight?.rounds ?? 0, fight };
  }
  return { members: f.totals ?? [], rounds: f.fought_rounds ?? 0 };
}

/** `1 h 06 m of 1 h 42 m`: the fighting the meter counts over, and the window. */
export function combatShare(rounds: number, roundMs: number, windowMs: number | undefined): string {
  const fought = (rounds * roundMs) / 60_000;
  const f = rounds === 0 ? "none" : fought < 1 ? `${Math.round((rounds * roundMs) / 1000)} s` : duration(fought);
  if (windowMs === undefined || windowMs <= 0) return f;
  return `${f} of ${duration(windowMs / 60_000)}`;
}

// ---- damage per round over time ----

/** The members' colours on the chart, in the order of the answer's `members`. */
export const MEMBER_TOKENS = [
  "--game-lightcyan",
  "--game-lightblue",
  "--game-lightmagenta",
  "--game-yellow",
  "--game-lightgreen",
  "--game-lightred",
];

export interface TimePoint {
  /** The step's start, unix ms. */
  at: number;
  /** Each member's damage per unit, in the order of `members`. */
  values: number[];
}

export interface TimeMark {
  at: number;
  kind: "moved" | "fled" | "died";
  label: string;
}

export interface TimeSeries {
  members: string[];
  points: TimePoint[];
  /** Minutes a point covers: 1, more for a long window. */
  step: number;
  marks: TimeMark[];
  /** The highest stacked total. */
  max: number;
  from: number;
  to: number;
}

/** At most this many points on the chart: a long run's minutes are summed into steps. The
 * brain sends no more (`FIGHT_POINTS`), already in steps of `minute_step` minutes; this sums an
 * older brain's minutes the same way. */
export const MAX_POINTS = 120;

/** The brain's steps (`minutes`, each `minute_step` minutes) as points of damage per unit,
 * stacked by member. A step with no fight has no point: damage per round there is not zero
 * but nothing. */
export function timeSeries(f: FightsMessage, units: Units, names: Record<string, string>): TimeSeries {
  const roundMs = f.round_ms || ROUND_MS;
  const minutes = (f.minutes ?? []).map((m) => ({ at: Date.parse(m.at), rounds: m.rounds, damage: m.damage }));
  const members = f.members;
  const from = minutes.length ? minutes[0].at : 0;
  const sent = Math.max(1, f.minute_step ?? 1);
  const to = minutes.length ? minutes[minutes.length - 1].at + sent * 60_000 : 0;
  const span = Math.max(1, Math.round((to - from) / 60_000));
  const step = Math.max(sent, Math.ceil(span / MAX_POINTS));
  const steps = new Map<number, { rounds: number; damage: number[] }>();
  for (const m of minutes) {
    const i = Math.floor((m.at - from) / (step * 60_000));
    const s = steps.get(i) ?? { rounds: 0, damage: members.map(() => 0) };
    s.rounds += m.rounds;
    m.damage.forEach((d, j) => {
      if (j < s.damage.length) s.damage[j] += d;
    });
    steps.set(i, s);
  }
  const points = [...steps.entries()]
    .sort((a, b) => a[0] - b[0])
    .filter(([, s]) => s.rounds > 0)
    .map(([i, s]) => ({
      at: from + i * step * 60_000,
      values: s.damage.map((d) => inUnits(d / s.rounds, units, roundMs)),
    }));
  const max = Math.max(0, ...points.map((p) => p.values.reduce((a, b) => a + b, 0)));
  const marks: TimeMark[] = (f.marks ?? []).map((m) => ({
    at: Date.parse(m.at),
    kind: m.kind,
    label:
      m.kind === "moved"
        ? `moved to ${m.area ?? "another area"}`
        : `${m.who ? (names[m.who] ?? m.who) : "someone"} ${m.kind === "fled" ? "fled" : "died"}`,
  }));
  return { members: members.map((m) => names[m] ?? m), points, step, marks, max, from, to };
}

/** The stacked bands as SVG paths, one per member (bottom first), in a `w` × `h` box with the
 * highest total at `top`. With one point a band is a thin column. */
export function stackPaths(s: TimeSeries, w: number, h: number, top = s.max): string[] {
  if (s.points.length === 0 || top <= 0) return s.members.map(() => "");
  const span = Math.max(1, s.to - s.from);
  const half = s.points.length === 1 ? Math.min(6, w / 2) : 0;
  const x = (at: number) => (s.points.length === 1 ? w / 2 : ((at - s.from) / span) * w);
  const y = (v: number) => h - (v / top) * h;
  const r = (n: number) => Math.round(n * 10) / 10;
  const below = s.points.map(() => 0);
  return s.members.map((_, j) => {
    const lower = [...below];
    const upper = s.points.map((p, i) => (below[i] += p.values[j] ?? 0));
    const xs = s.points.map((p) => x(p.at));
    const up = xs.flatMap((px, i) => (half ? [[px - half, upper[i]], [px + half, upper[i]]] : [[px, upper[i]]]));
    const down = xs
      .flatMap((px, i) => (half ? [[px - half, lower[i]], [px + half, lower[i]]] : [[px, lower[i]]]))
      .reverse();
    return [...up, ...down].map(([px, v], i) => `${i ? "L" : "M"}${r(px)},${r(y(v))}`).join("") + "Z";
  });
}

/** Where on the chart's x axis `at` falls, 0 to `w`. */
export function xOf(s: TimeSeries, at: number, w: number): number {
  if (s.points.length === 1) return w / 2;
  return Math.max(0, Math.min(w, ((at - s.from) / Math.max(1, s.to - s.from)) * w));
}

// ---- rounds to clear a room ----

export interface RoundsLine {
  label: string;
  fights: number;
  /** Of all fights. */
  share: number;
}

/** The four bins as lines: `1 round`, `2`, `3–5`, `6+`. */
export function roundsLines(bins: RoundsBin[]): RoundsLine[] {
  const total = bins.reduce((s, b) => s + b.fights, 0);
  const label = (r: string) => (r === "1" ? "1 round" : r.replace("-", "–"));
  return bins.map((b) => ({ label: label(b.rounds), fights: b.fights, share: total > 0 ? b.fights / total : 0 }));
}

// ---- where the time goes ----

export type TimeKind = "rest" | "walk" | "wait" | "fight" | "upkeep";

export const TIME_KINDS: { kind: TimeKind; label: string; token: string; title: string }[] = [
  { kind: "rest", label: "Resting", token: "--state-resting", title: "Resting, or waiting to rest, or healing" },
  { kind: "walk", label: "Walking", token: "--game-darkgray", title: "Walking: the loop, a Go to, to a rest and back" },
  { kind: "wait", label: "Waiting", token: "--line-strong", title: "Nothing to do: waiting for a monster, or for the party" },
  { kind: "fight", label: "Fighting", token: "--state-fighting", title: "Fighting, or in combat, and fleeing" },
  { kind: "upkeep", label: "Upkeep", token: "--state-loot", title: "Picking up, casting blessings, sneaking" },
];

export interface TimeShare {
  kind: TimeKind;
  label: string;
  secs: number;
  share: number;
}

export interface TimeGoes {
  lines: TimeShare[];
  /** The members' seconds summed. */
  secs: number;
  sentence: string;
}

/** Each member's run time summed by kind (paused and away left out: the bot was not playing),
 * fleeing counted as fighting; with a sentence on what it means for the pace. */
export function timeGoes(times: (TimeSpent | undefined)[]): TimeGoes {
  const sum: Record<TimeKind, number> = { rest: 0, walk: 0, wait: 0, fight: 0, upkeep: 0 };
  for (const t of times) {
    if (!t) continue;
    sum.rest += t.rest_secs;
    sum.walk += t.walk_secs;
    sum.wait += t.wait_secs;
    sum.fight += t.fight_secs + t.flee_secs;
    sum.upkeep += t.upkeep_secs;
  }
  const secs = Object.values(sum).reduce((a, b) => a + b, 0);
  const lines = TIME_KINDS.map((k) => ({ kind: k.kind, label: k.label, secs: sum[k.kind], share: secs > 0 ? sum[k.kind] / secs : 0 }));
  return { lines, secs, sentence: paceSentence(lines, secs) };
}

function paceSentence(lines: TimeShare[], secs: number): string {
  if (secs <= 0) return "No run time counted yet.";
  const pct = (s: number) => `${Math.round(s * 100)}%`;
  const fight = lines.find((l) => l.kind === "fight")?.share ?? 0;
  const most = [...lines].filter((l) => l.kind !== "fight").sort((a, b) => b.secs - a.secs)[0];
  const head = `Fighting is ${pct(fight)} of the time`;
  if (fight >= 0.5) return `${head}: killing faster is what would speed the run up most.`;
  return `${head}, ${most.label.toLowerCase()} ${pct(most.share)}: the time between fights sets the pace more than damage does.`;
}

// ---- the fights ----

/** A source as an opener says it: `2 swings`, `earthquake`, `elemental fury ×2`. */
export function openerText(o: FightOpener): string {
  switch (o.kind) {
    case "swing":
      return `${o.lines} swing${o.lines === 1 ? "" : "s"}`;
    case "backstab":
      return "backstab";
    case "opening":
      return "opening";
    case "weave":
      return o.lines > 1 ? `weave ×${o.lines}` : "weave";
    case "shield":
      return "shield";
    default: {
      const name = o.name ?? o.kind;
      return o.lines > 1 ? `${name} ×${o.lines}` : name;
    }
  }
}

export interface Overkill {
  /** Whole per cent of the damage. */
  pct: number;
  /** From some of the fights only: an estimate for the rest. */
  about: boolean;
  title: string;
}

export interface GroupLine {
  held: string;
  times: number;
  damage: number;
  perKill: number;
  overkill?: Overkill;
  opener?: { name: string; what: string };
  expEach: number;
}

const OVERKILL_TITLE =
  "Damage beyond the hit points the monster had left, from the pack's hit points and the party's own lines on it";

/** The one-round fights as rows, as the brain grouped them by what the room held. */
export function groupLines(groups: FightGroup[], names: Record<string, string>): GroupLine[] {
  return groups.map((g) => {
    let overkill: Overkill | undefined;
    if (g.overkill_per_mille !== undefined) {
      const of = g.overkill_of ?? g.times;
      const about = of < g.times;
      overkill = {
        pct: Math.round(g.overkill_per_mille / 10),
        about,
        title: about
          ? `About: known for ${of} of the ${g.times} fights. The rest had an area spell, a second monster of a name, or one without hit points in the pack, so what each monster took is not shown`
          : OVERKILL_TITLE,
      };
    }
    return {
      held: g.held,
      times: g.times,
      damage: g.damage,
      perKill: g.per_kill,
      overkill,
      opener: g.opened_by ? { name: names[g.opened_by.member] ?? g.opened_by.member, what: openerText(g.opened_by) } : undefined,
      expEach: g.exp_each,
    };
  });
}

/** `38 of 61 · 62%`. */
export function oneRoundSummary(f: FightsMessage): string {
  const one = f.rounds.find((b) => b.rounds === "1")?.fights ?? 0;
  if (f.fights === 0) return "none yet";
  return `${one} of ${f.fights} · ${Math.round((one * 100) / f.fights)}%`;
}

export type ResultTone = "good" | "warn" | "bad" | "dim";

export interface LongerLine {
  key: string;
  /** `21:41:00`, the browser's time. */
  at: string;
  held: string;
  rounds: number;
  /** Damage per unit. */
  per: number;
  top?: { name: string; per: number };
  taken: number;
  result: string;
  tone: ResultTone;
  /** With area spells' unseen damage estimated, per unit; absent with none. */
  about?: number;
}

export function clock(rfc3339: string): string {
  const d = new Date(rfc3339);
  if (Number.isNaN(d.getTime())) return "";
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}

/** How a fight ended, in words. */
export function resultText(r: FightRow, names: Record<string, string>): { text: string; tone: ResultTone } {
  const who = r.who ? (names[r.who] ?? r.who) : undefined;
  const hp = r.hp_percent !== undefined ? ` at ${r.hp_percent}%` : "";
  switch (r.result) {
    case "cleared":
      return { text: "cleared", tone: "good" };
    case "fled":
      return { text: who ? `${who} fled${hp}` : `fled${hp}`, tone: "warn" };
    case "died":
      return { text: who ? `${who} died` : "died", tone: "bad" };
    case "left":
      return { text: "left", tone: "dim" };
    default:
      return { text: "under way", tone: "dim" };
  }
}

/** The fights of two rounds or more as rows, newest first. */
export function longerLines(rows: FightRow[], units: Units, roundMs: number, names: Record<string, string>): LongerLine[] {
  return rows.map((r, i) => {
    const rounds = Math.max(1, r.rounds);
    const per = (n: number) => inUnits(n / rounds, units, roundMs);
    const top = r.members[0];
    const extra = r.members.flatMap((m) => m.sources).reduce((s, x) => s + (x.about !== undefined ? x.about - x.damage : 0), 0);
    const hasAbout = r.members.some((m) => m.sources.some((x) => x.about !== undefined));
    const { text, tone } = resultText(r, names);
    return {
      key: `${r.started_at} ${i}`,
      at: clock(r.started_at),
      held: r.held,
      rounds: r.rounds,
      per: per(r.damage),
      top: top && r.members.length > 1 ? { name: names[top.member] ?? top.member, per: per(top.damage) } : undefined,
      taken: r.taken,
      result: text,
      tone,
      about: hasAbout ? per(r.damage + extra) : undefined,
    };
  });
}

/** The words for an area spell's estimate, for a tooltip. */
export const ABOUT_TITLE =
  "About: an area spell's line shows the first monster's amount only; this counts it once for every monster in the room at the cast. An estimate, in no total";

/** What the game never shows, said once at the foot. */
export const UNSEEN_NOTE =
  "Not counted, because the game prints no number for it: lasting damage (poison, burning), and the spells whose text has none. Healing is not counted yet.";

/** A whole number with thousands, `1,100`. */
export function whole(n: number): string {
  return Math.round(n).toLocaleString("en-US");
}
