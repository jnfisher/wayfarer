// The Play view's panes (C-167, docs/web-ui.md "Play"): who is on screen, in the roster's
// order; the presets under the roster; the grid for one to six panes; and the reading of a
// prefix on the input line (`2:rest`, `kas:n`, `party:n`, `all:rest`). Plain functions, so
// the tests drive them without Svelte.

import type { CharacterState, PartyStatus, SessionInfo } from "../proto";
import { partySessions } from "./parties";
import { rosterGroups } from "./shell";

/** The most panes on screen: today's page shows six tiles. */
export const MAX_PANES = 6;

/** The session ids in the roster's order: by party (leader first), then those on their own. */
export function rosterOrder(sessions: SessionInfo[], parties: PartyStatus[]): string[] {
  return rosterGroups(sessions, parties).flatMap((g) => g.rows.map((r) => r.info.id));
}

/** `ids` in the roster's order, those it does not list dropped, six at most, each once. */
export function inRosterOrder(ids: Iterable<string>, order: string[]): string[] {
  const want = new Set(ids);
  return order.filter((id) => want.has(id)).slice(0, MAX_PANES);
}

export type Preset = "one" | "fighters" | "party" | "all";

export const PRESETS: { preset: Preset; label: string; title: string }[] = [
  { preset: "one", label: "1 up", title: "The focused character alone" },
  { preset: "fighters", label: "Fighters", title: "Those in a fight or on a loop" },
  { preset: "party", label: "Party", title: "The focused character's party" },
  { preset: "all", label: "All", title: "Everyone (six at most)" },
];

/**
 * The panes a preset puts on screen, in the roster's order. "Fighters" are those in a fight or
 * on a loop; with none, the focused character alone, as for "1 up". "Party" is the focused
 * character's party (the character alone out of one).
 */
export function presetPanes(
  preset: Preset,
  order: string[],
  focused: string | undefined,
  characters: Record<string, CharacterState | undefined>,
  parties: PartyStatus[],
): string[] {
  const one = focused && order.includes(focused) ? [focused] : order.slice(0, 1);
  switch (preset) {
    case "one":
      return one;
    case "fighters": {
      const fighting = order.filter((id) => characters[id]?.in_combat || characters[id]?.bot?.task);
      return fighting.length > 0 ? inRosterOrder(fighting, order) : one;
    }
    case "party":
      return focused ? inRosterOrder(partySessions(parties, focused), order) : one;
    case "all":
      return order.slice(0, MAX_PANES);
  }
}

/** Tick or untick a character in the roster. The last pane is never taken off, and a seventh
 * is not put on. */
export function togglePane(shown: string[], id: string, order: string[]): string[] {
  if (shown.includes(id)) return shown.length > 1 ? shown.filter((s) => s !== id) : shown;
  if (shown.length >= MAX_PANES) return shown;
  return inRosterOrder([...shown, id], order);
}

/**
 * Who is on screen: the stored choice, in the roster's order, less those the gateway no longer
 * lists. With nobody left, the focused character (or the first).
 */
export function panesShown(stored: string[] | null, order: string[], focused: string | undefined): string[] {
  const kept = inRosterOrder(stored ?? [], order);
  if (kept.length > 0) return kept;
  if (focused && order.includes(focused)) return [focused];
  return order.slice(0, 1);
}

export interface PaneGrid {
  cols: number;
  rows: number;
}

/** One pane fills the view; two and three sit side by side; four is two by two; five and six
 * are three across, two down. */
export function paneGrid(count: number): PaneGrid {
  if (count <= 0) return { cols: 0, rows: 0 };
  if (count <= 3) return { cols: count, rows: 1 };
  if (count === 4) return { cols: 2, rows: 2 };
  return { cols: 3, rows: 2 };
}

export const PANES_KEY = "wayfarer.panes";

/** The panes chosen last in this browser; null when none were kept or storage is blocked. */
export function loadPanes(storage: Pick<Storage, "getItem"> | undefined): string[] | null {
  try {
    const raw = storage?.getItem(PANES_KEY);
    if (!raw) return null;
    const v: unknown = JSON.parse(raw);
    return Array.isArray(v) && v.every((x) => typeof x === "string") ? v : null;
  } catch {
    return null;
  }
}

export function savePanes(storage: Pick<Storage, "setItem"> | undefined, ids: string[]): void {
  try {
    storage?.setItem(PANES_KEY, JSON.stringify(ids));
  } catch {
    // Full or blocked: the choice holds until a reload.
  }
}

/** Who a line goes to without a prefix: the focused pane, everyone shown, or the whole party. */
export type Reach = "focused" | "shown" | "party";

export const REACHES: { reach: Reach; label: string }[] = [
  { reach: "focused", label: "focused pane" },
  { reach: "shown", label: "everyone shown" },
  { reach: "party", label: "whole party" },
];

/** What a prefix names. */
export type Address =
  | { kind: "pane"; index: number }
  | { kind: "name"; id: string }
  | { kind: "party" }
  | { kind: "all" };

export interface ReadLine {
  /** What the prefix named; null without one (the line goes by the reach). */
  address: Address | null;
  /** What is sent. */
  text: string;
}

/**
 * Read a typed line's prefix. A prefix is one only when the text before the first colon is a
 * pane's number (`2:rest`), `party`, `all`, or the start of exactly one character's name
 * (`kas:n`, any case); the text after it is sent, without the spaces it starts with. Anything
 * else is sent as typed, and a line starting `\` is sent without the `\` and never read as a
 * prefix.
 */
export function readLine(
  line: string,
  panes: number,
  sessions: Pick<SessionInfo, "id" | "name">[],
): ReadLine {
  if (line.startsWith("\\")) return { address: null, text: line.slice(1) };
  const m = /^([^\s:]+):(.*)$/s.exec(line);
  if (!m) return { address: null, text: line };
  const head = m[1].toLowerCase();
  const text = m[2].replace(/^\s+/, "");
  if (/^\d+$/.test(head)) {
    const n = Number(head);
    return n >= 1 && n <= panes ? { address: { kind: "pane", index: n - 1 }, text } : { address: null, text: line };
  }
  if (head === "party") return { address: { kind: "party" }, text };
  if (head === "all") return { address: { kind: "all" }, text };
  const named = sessions.filter((s) => s.name.toLowerCase().startsWith(head));
  return named.length === 1 ? { address: { kind: "name", id: named[0].id }, text } : { address: null, text: line };
}

export interface Targets {
  shown: string[];
  focused: string | undefined;
  order: string[];
  parties: PartyStatus[];
  /** Those in the realm, for `all:`. */
  inRealm: string[];
}

/** Who a line goes to, in the roster's order. */
export function targetsOf(address: Address | null, reach: Reach, t: Targets): string[] {
  const party = () => (t.focused ? sortBy(partySessions(t.parties, t.focused), t.order) : []);
  if (address) {
    switch (address.kind) {
      case "pane":
        return t.shown[address.index] ? [t.shown[address.index]] : [];
      case "name":
        return [address.id];
      case "party":
        return party();
      case "all":
        return sortBy(t.inRealm, t.order);
    }
  }
  switch (reach) {
    case "focused":
      return t.focused ? [t.focused] : [];
    case "shown":
      return t.shown;
    case "party":
      return party();
  }
}

function sortBy(ids: string[], order: string[]): string[] {
  const want = new Set(ids);
  return order.filter((id) => want.has(id));
}

/** The party chip's words on a pane: `Leading 4` (the followers), `Following Elsabet`,
 * `Separated`; the tile's chip names every follower, which a pane has no room for. */
export function paneChipText(parties: PartyStatus[], session: string, chip: { text: string; tone: string }): string {
  if (chip.tone !== "leader") return chip.text;
  const p = parties.find((q) => q.party.leader === session);
  return `Leading ${p?.party.followers.length ?? 0}`;
}

/** The state token the dot before a pane's name is drawn in. */
export function stateDot(info: Pick<SessionInfo, "state">, c: CharacterState | null | undefined): string {
  switch (info.state) {
    case "realm":
      break;
    case "lost":
      return "--state-danger";
    case "closed":
      return "--state-off";
    default:
      return "--conn-connecting";
  }
  if (c?.hp !== undefined && c.hp < 0) return "--state-danger";
  switch (c?.bot?.state) {
    case "running":
      return c.in_combat ? "--state-fighting" : c.resting ? "--state-resting" : "--state-running";
    case "paused":
      return "--state-paused";
    default:
      return "--state-off";
  }
}

/** How full a bar is, 0 to 1; 0 while the maximum is not known. */
export function fraction(value: number | undefined, max: number | undefined): number {
  if (value === undefined || !max || max <= 0) return 0;
  return Math.max(0, Math.min(1, value / max));
}

/** Whether the pane shows a mana bar: the class has mana (a Warrior's prompt has none). */
export function showsMana(c: CharacterState | null | undefined): boolean {
  return !!c && !!c.mana_max && c.mana_max > 0;
}
