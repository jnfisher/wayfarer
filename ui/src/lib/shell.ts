// The new page's shell (C-166, docs/web-ui.md "The new page"): the roster's groups and rows,
// Pause all, and the party's exp per hour on the top bar. Plain functions over the state
// App.svelte keeps, so the tests drive them without Svelte.

import type { BotAction, CharacterState, PartyStatus, SessionInfo } from "../proto";
import { hasRoute } from "./bot";

/** A row of the roster: the session and its place in the gateway's list (for `Alt+n`). */
export interface RosterRow {
  info: SessionInfo;
  index: number;
}

export interface RosterGroup {
  /** `Penny's party`, or `On their own`. */
  title: string;
  /** The party's leader, the first row; absent for those on their own. */
  leader?: string;
  rows: RosterRow[];
}

export const ON_THEIR_OWN = "On their own";

/**
 * Every character, grouped by party (the leader first, then the followers in the party's
 * order), the parties in the brain's order, and those in none last under "On their own".
 * A member the gateway no longer lists is left out; a party with nobody listed is too.
 */
export function rosterGroups(sessions: SessionInfo[], parties: PartyStatus[]): RosterGroup[] {
  const index = new Map(sessions.map((s, i) => [s.id, i]));
  const placed = new Set<string>();
  const groups: RosterGroup[] = [];
  for (const p of parties) {
    const ids = [p.party.leader, ...p.party.followers].filter((id) => index.has(id) && !placed.has(id));
    if (ids.length === 0) continue;
    ids.forEach((id) => placed.add(id));
    const leader = sessions[index.get(p.party.leader)!]?.name ?? p.party.leader;
    groups.push({
      title: `${leader}'s party`,
      leader: p.party.leader,
      rows: ids.map((id) => ({ info: sessions[index.get(id)!], index: index.get(id)! })),
    });
  }
  const alone = sessions.flatMap((info, i) => (placed.has(info.id) ? [] : [{ info, index: i }]));
  if (alone.length > 0) groups.push({ title: ON_THEIR_OWN, rows: alone });
  return groups;
}

/** One word for what a character is doing, for the roster. */
export function doingWord(info: SessionInfo, c: CharacterState | null | undefined): string {
  switch (info.state) {
    case "closed":
      return "Offline";
    case "lost":
      return "Reconnecting";
    case "menu":
      return "At the menu";
    case "realm":
      break;
    default:
      return "Connecting";
  }
  if (c?.hp !== undefined && c.hp < 0) return "Dying";
  const bot = c?.bot;
  if (!bot || bot.state === "stopped") return "Manual";
  if (bot.state === "paused") return "Paused";
  const first = bot.doing?.trim().split(/\s+/)[0]?.toLowerCase();
  if (first === "attacking" || c?.in_combat) return "Fighting";
  if (first) return first[0].toUpperCase() + first.slice(1);
  if (c?.resting) return "Resting";
  if (c?.walking || bot.journey) return "Walking";
  return "Waiting";
}

/** The tone of a small HP bar: the state token's name. */
export function hpTone(c: CharacterState | null | undefined): "health" | "warning" | "danger" | "off" {
  if (c?.hp === undefined || !c.hp_max) return "off";
  const f = c.hp / c.hp_max;
  return f > 0.5 ? "health" : f > 0.25 ? "warning" : "danger";
}

/** How full the HP bar is, 0 to 1. */
export function hpFraction(c: CharacterState | null | undefined): number {
  if (c?.hp === undefined || !c.hp_max) return 0;
  return Math.max(0, Math.min(1, c.hp / c.hp_max));
}

/** A character's exp per hour: its run's, while it has one. */
export function expPerHour(c: CharacterState | null | undefined): number | undefined {
  return c?.run?.exp_per_hour;
}

/** The party's exp per hour: the sum over the characters in the realm (none with no run). */
export function partyExpPerHour(sessions: SessionInfo[], characters: Record<string, CharacterState>): number {
  return sessions
    .filter((s) => s.state === "realm")
    .reduce((sum, s) => sum + (expPerHour(characters[s.id]) ?? 0), 0);
}

/** `18.9k`, `850`, `1.2M`; `—` when unknown. */
export function rate(n: number | undefined): string {
  if (n === undefined || !Number.isFinite(n)) return "—";
  const v = Math.round(n);
  if (Math.abs(v) < 1000) return String(v);
  if (Math.abs(v) < 1_000_000) return `${(v / 1000).toFixed(1)}k`;
  return `${(v / 1_000_000).toFixed(1)}M`;
}

/** The sparkline's samples: `[ms, exp per hour]`, the last hour. */
export type ExpHistory = [number, number][];

export const HISTORY_MS = 60 * 60 * 1000;
/** How often the top bar samples the party's exp per hour. */
export const SAMPLE_MS = 60 * 1000;

/** The history with a sample at `now`, and none older than an hour. */
export function addSample(history: ExpHistory, now: number, value: number): ExpHistory {
  return [...history.filter(([at]) => at > now - HISTORY_MS), [now, value]];
}

/** The sparkline's points in a `width` by `height` box: time across (the last hour), exp per
 * hour up from zero. Empty with fewer than two samples. */
export function sparkline(history: ExpHistory, now: number, width: number, height: number): string {
  if (history.length < 2) return "";
  const top = Math.max(1, ...history.map(([, v]) => v));
  return history
    .map(([at, v]) => {
      const x = ((at - (now - HISTORY_MS)) / HISTORY_MS) * width;
      const y = height - (v / top) * (height - 1) - 0.5;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}

/** A bot Pause all holds: whether it had a loop or Go to when paused, which decides what it
 * looks like while held and how it is put back. */
export interface HeldBot {
  id: string;
  route: boolean;
}

/**
 * Pause all (`Shift+F9`, the top bar): with none held, pause every running bot (as `F9` does for
 * one) and hold them; with some held, put back those still held (as `F9` does) and hold none. A
 * held bot the player has since resumed or stopped by hand is let go. (Any bot still held
 * makes a press put back, so the pausing branch never has held bots to merge with.)
 *
 * A bot with a loop or Go to pauses (`paused`, put back with `resume`); one with neither is
 * turned off by `pause` (the brain's `pause()`: with nothing to go on with, pausing is turning
 * the bot off), so it is held while `stopped` and put back with `start`. Caveat: a routeless
 * held bot the player stops by hand meanwhile looks the same, and is started again.
 */
export function pauseAll(
  sessions: SessionInfo[],
  characters: Record<string, CharacterState>,
  held: HeldBot[],
): { send: [string, BotAction][]; held: HeldBot[] } {
  const still = stillHeld(characters, held);
  if (still.length > 0) return { send: still.map((h) => [h.id, h.route ? "resume" : "start"]), held: [] };
  const running = sessions
    .filter((s) => characters[s.id]?.bot?.state === "running")
    .map((s) => ({ id: s.id, route: hasRoute(characters[s.id]?.bot) }));
  return { send: running.map((h) => [h.id, "pause"]), held: running };
}

/** The held bots still held: paused if they had a route, off if they had none. */
export function stillHeld(characters: Record<string, CharacterState>, held: HeldBot[]): HeldBot[] {
  return held.filter((h) => characters[h.id]?.bot?.state === (h.route ? "paused" : "stopped"));
}

/** The button's words: `Pause all`, or `Resume 4` while it holds four. */
export function pauseAllLabel(characters: Record<string, CharacterState>, held: HeldBot[]): string {
  const n = stillHeld(characters, held).length;
  return n > 0 ? `Resume ${n}` : "Pause all";
}

/** The new page's views (C-170): Command first, where the page opens; Play beside it. */
/** `settings` is a full view too (C-174), opened from the menu, Alt+T or a pane's ⋯, with no
 * tab of its own. */
export type View = "command" | "play" | "damage" | "combat" | "settings";

export const VIEWS: { view: View; label: string; title: string }[] = [
  { view: "command", label: "Command", title: "Every character as a card, by party; the focused one's room, log and attacks" },
  { view: "play", label: "Play", title: "The characters' terminals, one to six, and the input line" },
  { view: "damage", label: "Damage", title: "How the party fights: damage per round by source, rounds to clear a room, where the time goes" },
  { view: "combat", label: "Combat", title: "One character's attacks by source and element, what it took, each monster, the run (Alt+S)" },
];

/** What the new page's menu opens: today's drawer tabs and overlays, and the way back. */
export type MenuItem =
  | "parties"
  | "blessings"
  | "monster-rules"
  | "gear"
  | "stats"
  | "settings"
  | "accounts"
  | "dev"
  | "help"
  | "map"
  | "old";

/** The panels the new page opens over the view (C-175), one at a time: today's drawer tabs
 * that have no view of their own, the gear planner and the help. */
export type OverPanel = "parties" | "blessings" | "gear" | "stats" | "accounts" | "dev" | "help";

export const OVER_PANELS: { panel: OverPanel; title: string; keys: string; character: boolean }[] = [
  { panel: "parties", title: "Parties", keys: "Alt+P", character: false },
  { panel: "blessings", title: "Blessings", keys: "Alt+B", character: false },
  // The planner has a character picker of its own in its header.
  { panel: "gear", title: "Gear planner", keys: "Alt+E", character: false },
  { panel: "stats", title: "Stats", keys: "", character: true },
  { panel: "accounts", title: "Accounts", keys: "Alt+A", character: false },
  { panel: "dev", title: "Dev", keys: "Alt+D", character: true },
  { panel: "help", title: "Help", keys: "?", character: false },
];

/** The panel a menu item opens over the view, if it is one. */
export function overPanelOf(item: MenuItem): OverPanel | null {
  return OVER_PANELS.some((p) => p.panel === item) ? (item as OverPanel) : null;
}

/** A panel's key or menu pick: it opens (in place of any other), and again closes it. */
export function togglePanel(open: OverPanel | null, panel: OverPanel): OverPanel | null {
  return open === panel ? null : panel;
}

/** The menu, in its order, with each item's key (as today's). */
export const MENU: { item: MenuItem; label: string; keys: string }[] = [
  { item: "map", label: "Map", keys: "Alt+M" },
  { item: "parties", label: "Parties", keys: "Alt+P" },
  { item: "blessings", label: "Blessings", keys: "Alt+B" },
  { item: "monster-rules", label: "Monster rules", keys: "" },
  { item: "gear", label: "Gear planner", keys: "Alt+E" },
  // On the new page Alt+S opens the Combat view (C-173); the stats tab stays in the menu.
  { item: "stats", label: "Stats", keys: "" },
  { item: "settings", label: "Settings", keys: "Alt+T" },
  { item: "accounts", label: "Accounts", keys: "Alt+A" },
  { item: "dev", label: "Dev", keys: "Alt+D" },
  { item: "help", label: "Help", keys: "?" },
  { item: "old", label: "Old page", keys: "" },
];
