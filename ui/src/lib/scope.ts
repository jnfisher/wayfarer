// Whose fights the Damage and Combat views show: their own choice, kept apart from Play's
// focus. One pill per party, one per character in no party, and "All"; a party's members are
// a second row. The two views share it, so moving between them stays on the same group; a
// "Follow Play" switch puts it back on the focused character's group. The map keeps
// following Play. Plain functions over App's state, so the tests drive them without Svelte.

import type { CharacterState, PartyStatus, SessionInfo } from "../proto";
import { fightsQuery, inUnits, type FightsMessage, type Units, type When } from "./damage";
import type { Names } from "./parties";
import { expPerHour } from "./shell";

/** What the views were asked to show: every group, or one group and maybe one member. */
export interface Scope {
  /** `all`, or a group's key ({@link ScopeGroup.key}). */
  group: string;
  /** One member of the group; absent for the whole group. */
  member?: string;
}

export const ALL = "all";

export interface ScopeGroup {
  /** `party <id>` or `solo <session>`. */
  key: string;
  /** `Rocco's party`, or the character's name. */
  label: string;
  /** The leader, or the character on its own: who a party's fights are asked by. */
  leader: string;
  /** The leader first, then the followers in the party's order. */
  members: string[];
  party: boolean;
}

/** The groups in pill order: the parties in the brain's order, then those in no party in the
 * gateway's order. A member the gateway no longer lists is left out; a party with nobody
 * listed is too. */
export function scopeGroups(sessions: SessionInfo[], parties: PartyStatus[], names: Names): ScopeGroup[] {
  const listed = new Set(sessions.map((s) => s.id));
  const placed = new Set<string>();
  const groups: ScopeGroup[] = [];
  for (const p of parties) {
    const members = [p.party.leader, ...p.party.followers].filter((id) => listed.has(id) && !placed.has(id));
    if (members.length === 0) continue;
    members.forEach((id) => placed.add(id));
    const leader = members[0];
    groups.push({
      key: `party ${p.party.id}`,
      label: `${names[p.party.leader] ?? p.party.leader}'s party`,
      leader,
      members,
      party: true,
    });
  }
  for (const s of sessions) {
    if (placed.has(s.id)) continue;
    groups.push({ key: `solo ${s.id}`, label: names[s.id] ?? s.name ?? s.id, leader: s.id, members: [s.id], party: false });
  }
  return groups;
}

/** The group a character is in. */
export function groupOf(groups: ScopeGroup[], id: string | undefined): ScopeGroup | undefined {
  return id ? groups.find((g) => g.members.includes(id)) : undefined;
}

/** What Play shows, as a scope: the focused character's group, all of it. */
export function followScope(groups: ScopeGroup[], focusedId: string | undefined): Scope {
  const g = groupOf(groups, focusedId);
  return g ? { group: g.key } : { group: ALL };
}

/** A scope that still names what is there: a party that broke up or a character that left a
 * group shows the member's group now; a group with nobody left shows All. */
export function liveScope(scope: Scope, groups: ScopeGroup[]): Scope {
  if (scope.group === ALL) return { group: ALL };
  const g = groups.find((x) => x.key === scope.group);
  if (g) return scope.member && g.members.includes(scope.member) ? scope : { group: g.key };
  // `solo x` names its character as much as its group.
  const who = scope.member ?? (scope.group.startsWith("solo ") ? scope.group.slice(5) : undefined);
  const now = groupOf(groups, who);
  if (!now) return { group: ALL };
  return now.party && scope.member ? { group: now.key, member: scope.member } : { group: now.key };
}

/** What the views show: Play's group when following, else the kept scope as it stands now. */
export function shownScope(scope: Scope, follow: boolean, groups: ScopeGroup[], focusedId: string | undefined): Scope {
  return follow ? followScope(groups, focusedId) : liveScope(scope, groups);
}

/** The one character Combat shows for a scope: the member chosen, else the focused character
 * when it is in the group, else the leader. None for All. */
export function combatCharacter(scope: Scope, groups: ScopeGroup[], focusedId: string | undefined): string | undefined {
  if (scope.member) return scope.member;
  const g = groups.find((x) => x.key === scope.group);
  if (!g) return undefined;
  return focusedId && g.members.includes(focusedId) ? focusedId : g.leader;
}

/** In a fight now: any member of the group. */
export function inCombat(ids: string[], characters: Record<string, CharacterState> | null): boolean {
  return ids.some((id) => !!characters?.[id]?.in_combat);
}

// ---- kept between page loads ----

export const SCOPE_STORE = "wayfarer.fightScope";

export interface Kept {
  scope: Scope;
  follow: boolean;
  when: When;
  units: Units;
  window: "reset" | "hour" | "day";
}

export const KEPT_DEFAULT: Kept = { scope: { group: ALL }, follow: true, when: "run", units: "round", window: "reset" };

/** The views' choices as last kept, each falling back to its default when missing or odd. */
export function loadKept(storage: Pick<Storage, "getItem"> | undefined): Kept {
  let raw: unknown;
  try {
    raw = JSON.parse(storage?.getItem(SCOPE_STORE) ?? "null");
  } catch {
    raw = null;
  }
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const s = (r.scope && typeof r.scope === "object" ? r.scope : {}) as Record<string, unknown>;
  const pick = <T extends string>(v: unknown, of: readonly T[], d: T): T => (of.includes(v as T) ? (v as T) : d);
  return {
    scope: {
      group: typeof s.group === "string" && s.group ? s.group : ALL,
      ...(typeof s.member === "string" && s.member ? { member: s.member } : {}),
    },
    follow: typeof r.follow === "boolean" ? r.follow : KEPT_DEFAULT.follow,
    when: pick(r.when, ["fight", "ten", "run"] as const, KEPT_DEFAULT.when),
    units: pick(r.units, ["round", "second"] as const, KEPT_DEFAULT.units),
    window: pick(r.window, ["reset", "hour", "day"] as const, KEPT_DEFAULT.window),
  };
}

export function saveKept(storage: Pick<Storage, "setItem"> | undefined, kept: Kept): void {
  try {
    storage?.setItem(SCOPE_STORE, JSON.stringify(kept));
  } catch {
    // A full or blocked storage keeps nothing; the views still work.
  }
}

// ---- the overview on All ----

/** How the overview asks a group's fights: by its leader, as a party when it is one. */
export function overviewAsk(g: ScopeGroup): { session: string; party: boolean } {
  return { session: g.leader, party: g.party };
}

/** The window's start for Damage's "which fights", over a group's members' runs. */
export function damageSince(when: When, now: number, g: ScopeGroup, characters: Record<string, CharacterState> | null): string | undefined {
  return fightsQuery(when, now, g.members.map((id) => characters?.[id]?.run?.run_started_at)).since;
}

/** The window's start for Combat's window: the last hour or day, or since the earliest of the
 * members' combat resets (null until every member's is known). */
export function combatSince(window: "reset" | "hour" | "day", now: number, resets: (string | undefined)[]): string | null {
  const iso = (t: number) => new Date(t).toISOString().replace(/\.\d{3}Z$/, "Z");
  if (window === "hour") return iso(now - 3_600_000);
  if (window === "day") return iso(now - 86_400_000);
  if (resets.some((r) => r === undefined)) return null;
  return [...(resets as string[])].sort()[0] ?? null;
}

export interface OverviewMember {
  id: string;
  name: string;
  /** Damage per unit over the group's rounds. */
  per: number;
  /** Of the group's damage. */
  share: number;
  inCombat: boolean;
}

export interface OverviewRow {
  key: string;
  label: string;
  leader: string;
  party: boolean;
  inCombat: boolean;
  /** Undefined until the brain answers. */
  fights?: number;
  /** The group's damage per unit over the rounds it fought. */
  per?: number;
  /** Rounds a fight took on average. */
  roundsToClear?: number;
  /** The members' runs summed; undefined with no run. */
  expPerHour?: number;
  /** Of the highest `per` among the rows: the bar's length. */
  width: number;
  members: OverviewMember[];
}

/** Rounds a fight took on average: the one-round fights and the longer ones' average. */
export function roundsToClear(f: FightsMessage): number | undefined {
  if (f.fights <= 0) return undefined;
  const one = f.rounds.find((b) => b.rounds === "1")?.fights ?? 0;
  return (one + (f.longer * f.longer_rounds_tenths) / 10) / (one + f.longer || 1);
}

/** One row per group, from each group's `fights` answer (absent while asked). */
export function overviewRows(
  groups: ScopeGroup[],
  answers: (FightsMessage | undefined)[],
  characters: Record<string, CharacterState> | null,
  units: Units,
  names: Names,
): OverviewRow[] {
  const rows = groups.map((g, i): OverviewRow => {
    const f = answers[i];
    const rounds = f?.fought_rounds ?? 0;
    const per = (n: number) => (rounds > 0 ? inUnits(n / rounds, units, f?.round_ms) : 0);
    const damage = (f?.totals ?? []).reduce((s, m) => s + m.damage, 0);
    const rates = g.members.map((id) => expPerHour(characters?.[id])).filter((r): r is number => r !== undefined);
    return {
      key: g.key,
      label: g.label,
      leader: g.leader,
      party: g.party,
      inCombat: inCombat(g.members, characters),
      fights: f?.fights,
      per: f ? per(damage) : undefined,
      roundsToClear: f ? roundsToClear(f) : undefined,
      expPerHour: rates.length ? rates.reduce((a, b) => a + b, 0) : undefined,
      width: 0,
      members: g.members.map((id) => {
        const d = f?.totals?.find((m) => m.member === id)?.damage ?? 0;
        return {
          id,
          name: names[id] ?? id,
          per: per(d),
          share: damage > 0 ? d / damage : 0,
          inCombat: !!characters?.[id]?.in_combat,
        };
      }),
    };
  });
  const top = Math.max(0, ...rows.map((r) => r.per ?? 0));
  return rows.map((r) => ({ ...r, width: top > 0 ? (r.per ?? 0) / top : 0 }));
}

export interface OverviewTotal {
  /** The groups' damage per unit added up: they fight apart, so side by side it adds. */
  per?: number;
  fights: number;
  /** Over every fight, each group's weighted by its fights. */
  roundsToClear?: number;
  expPerHour?: number;
}

export function overviewTotal(rows: OverviewRow[]): OverviewTotal {
  const answered = rows.filter((r) => r.fights !== undefined);
  const fights = answered.reduce((s, r) => s + (r.fights ?? 0), 0);
  const weighted = answered.reduce((s, r) => s + (r.roundsToClear ?? 0) * (r.fights ?? 0), 0);
  const rates = rows.map((r) => r.expPerHour).filter((r): r is number => r !== undefined);
  return {
    per: answered.length ? answered.reduce((s, r) => s + (r.per ?? 0), 0) : undefined,
    fights,
    roundsToClear: fights > 0 ? weighted / fights : undefined,
    expPerHour: rates.length ? rates.reduce((a, b) => a + b, 0) : undefined,
  };
}
