// @vitest-environment jsdom
// Whose fights Damage and Combat show (lib/scope.ts): their own pills, kept apart from Play's
// focus unless "Follow Play" is on; the overview on All.
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import Damage from "../src/damage/Damage.svelte";
import Combat from "../src/combat/Combat.svelte";
import { fightsKey, type FightsMessage } from "../src/lib/damage";
import type { GatewayClient } from "../src/lib/gateway";
import {
  combatCharacter,
  combatSince,
  followScope,
  KEPT_DEFAULT,
  liveScope,
  loadKept,
  overviewRows,
  overviewTotal,
  roundsToClear,
  saveKept,
  scopeGroups,
  shownScope,
} from "../src/lib/scope";
import type { CharacterState, PartyStatus, SessionInfo } from "../src/proto";

afterEach(cleanup);

const names = { rocco: "Rocco", sasha: "Sasha", ivo: "Ivo", nell: "Nell" };
const session = (id: keyof typeof names): SessionInfo => ({ id, name: names[id], server: "local", state: "realm", last_seq: 0 });
const SESSIONS = (["ivo", "rocco", "nell", "sasha"] as const).map(session);
const PARTY = [{ party: { id: "p1", leader: "rocco", followers: ["sasha"] }, members: [] }] as unknown as PartyStatus[];
const GROUPS = scopeGroups(SESSIONS, PARTY, names);

function fights(session: string, over: Partial<FightsMessage> = {}): FightsMessage {
  return {
    type: "fights",
    session,
    members: [session],
    fights: 10,
    rounds: [
      { rounds: "1", fights: 6 },
      { rounds: "2", fights: 2 },
      { rounds: "3-5", fights: 2 },
      { rounds: "6+", fights: 0 },
    ],
    one_round: [],
    longer: 4,
    longer_rounds_tenths: 30,
    longer_rows: [],
    round_ms: 5000,
    fought_rounds: 18,
    totals: [{ member: session, damage: 1800, taken: 0, sources: [] }],
    ...over,
  } as FightsMessage;
}

describe("the groups", () => {
  it("are the parties first, then each character in no party, in the gateway's order", () => {
    expect(GROUPS.map((g) => [g.key, g.label, g.members])).toEqual([
      ["party p1", "Rocco's party", ["rocco", "sasha"]],
      ["solo ivo", "Ivo", ["ivo"]],
      ["solo nell", "Nell", ["nell"]],
    ]);
  });

  it("follow Play's focus to its group, or keep their own choice", () => {
    expect(followScope(GROUPS, "sasha")).toEqual({ group: "party p1" });
    expect(followScope(GROUPS, "nell")).toEqual({ group: "solo nell" });
    expect(followScope(GROUPS, undefined)).toEqual({ group: "all" });
    const mine = { group: "solo ivo" };
    expect(shownScope(mine, false, GROUPS, "sasha")).toEqual(mine);
    expect(shownScope(mine, true, GROUPS, "sasha")).toEqual({ group: "party p1" });
  });

  it("move with a party that breaks up or a character that joins one", () => {
    // Sasha left the party: the member pill now names her own group.
    const apart = scopeGroups(SESSIONS, [], names);
    expect(liveScope({ group: "party p1", member: "sasha" }, apart)).toEqual({ group: "solo sasha" });
    expect(liveScope({ group: "party p1" }, apart)).toEqual({ group: "all" });
    // Ivo joined Rocco's party.
    const joined = scopeGroups(SESSIONS, [{ party: { id: "p1", leader: "rocco", followers: ["sasha", "ivo"] }, members: [] }] as unknown as PartyStatus[], names);
    expect(liveScope({ group: "solo ivo" }, joined)).toEqual({ group: "party p1" });
    // A member no longer in the group falls back to the group.
    expect(liveScope({ group: "party p1", member: "nell" }, GROUPS)).toEqual({ group: "party p1" });
  });

  it("show Combat one character: the member, else Play's focus in the group, else the leader", () => {
    expect(combatCharacter({ group: "party p1", member: "sasha" }, GROUPS, "nell")).toBe("sasha");
    expect(combatCharacter({ group: "party p1" }, GROUPS, "sasha")).toBe("sasha");
    expect(combatCharacter({ group: "party p1" }, GROUPS, "nell")).toBe("rocco");
    expect(combatCharacter({ group: "all" }, GROUPS, "nell")).toBeUndefined();
  });

  it("are kept between page loads, an odd value falling back to the default", () => {
    const store = new Map<string, string>();
    const storage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) };
    expect(loadKept(storage)).toEqual(KEPT_DEFAULT);
    saveKept(storage, { scope: { group: "party p1", member: "sasha" }, follow: false, when: "ten", units: "second", window: "day" });
    expect(loadKept(storage)).toEqual({ scope: { group: "party p1", member: "sasha" }, follow: false, when: "ten", units: "second", window: "day" });
    store.set("wayfarer.fightScope", '{"when":"forever","follow":"yes"}');
    expect(loadKept(storage)).toEqual(KEPT_DEFAULT);
    store.set("wayfarer.fightScope", "{not json");
    expect(loadKept(storage)).toEqual(KEPT_DEFAULT);
  });
});

describe("the overview", () => {
  it("counts rounds to clear from the one-round fights and the longer ones' average", () => {
    // 6 fights of one round, 4 of three on average: 18 rounds over 10 fights.
    expect(roundsToClear(fights("ivo"))).toBeCloseTo(1.8);
    expect(roundsToClear(fights("ivo", { fights: 0 }))).toBeUndefined();
  });

  it("puts each group side by side, members beneath, the groups added up", () => {
    const characters = {
      rocco: { in_combat: true, run: { exp_per_hour: 1000 } },
      sasha: { run: { exp_per_hour: 500 } },
      ivo: { run: { exp_per_hour: 2000 } },
    } as unknown as Record<string, CharacterState>;
    const party = fights("rocco", {
      members: ["rocco", "sasha"],
      fought_rounds: 10,
      totals: [
        { member: "rocco", damage: 1500, taken: 0, sources: [] },
        { member: "sasha", damage: 500, taken: 0, sources: [] },
      ],
    });
    const rows = overviewRows(GROUPS, [party, fights("ivo"), undefined], characters, "round", names);
    expect(rows.map((r) => [r.label, r.per, r.expPerHour, r.inCombat, r.width])).toEqual([
      ["Rocco's party", 200, 1500, true, 1],
      ["Ivo", 100, 2000, false, 0.5],
      ["Nell", undefined, undefined, false, 0],
    ]);
    expect(rows[0].members.map((m) => [m.name, m.per, m.share, m.inCombat])).toEqual([
      ["Rocco", 150, 0.75, true],
      ["Sasha", 50, 0.25, false],
    ]);
    const total = overviewTotal(rows);
    expect(total.per).toBe(300);
    expect(total.fights).toBe(20);
    expect(total.expPerHour).toBe(3500);
    // Per second: a fifth.
    expect(overviewRows(GROUPS, [party], characters, "second", names)[0].per).toBe(40);
  });

  it("asks Combat's windows from the last hour or day, or the earliest reset once all are known", () => {
    const now = Date.parse("2026-12-18T12:00:00Z");
    expect(combatSince("hour", now, [])).toBe("2026-12-18T11:00:00Z");
    expect(combatSince("day", now, [])).toBe("2026-12-17T12:00:00Z");
    expect(combatSince("reset", now, ["2026-12-18T09:00:00Z", undefined])).toBeNull();
    expect(combatSince("reset", now, ["2026-12-18T09:00:00Z", "2026-12-18T08:00:00Z"])).toBe("2026-12-18T08:00:00Z");
  });
});

describe("the views", () => {
  function client() {
    return {
      requestFights: vi.fn(() => true),
      requestStats: vi.fn(() => true),
      requestCombatDetail: vi.fn(() => true),
      resetStats: vi.fn(() => true),
    };
  }
  const base = (c: ReturnType<typeof client>) => ({
    sessions: SESSIONS,
    parties: PARTY,
    names,
    characters: { rocco: { in_combat: true } } as Record<string, CharacterState>,
    focusedId: "nell",
    client: c as unknown as GatewayClient,
    fights: {} as Record<string, FightsMessage>,
    stats: {},
    live: true,
    offline: null,
  });

  it("Damage shows its own choice, not Play's: a pill per group, members beneath, a dot on who is fighting", async () => {
    const c = client();
    const onscope = vi.fn();
    const onfollow = vi.fn();
    const onplay = vi.fn();
    render(Damage, { ...base(c), scope: { group: "party p1" }, follow: false, onscope, onfollow, onplay });
    // Play is on Nell; Damage stays on Rocco's party.
    expect(c.requestFights).toHaveBeenCalledWith("rocco", true, undefined);
    expect(c.requestFights).not.toHaveBeenCalledWith("nell", expect.anything(), expect.anything());
    const tabs = screen.getAllByRole("tab").map((t) => t.textContent?.trim());
    expect(tabs).toEqual(["All", "Rocco's party", "Ivo", "Nell", "Party", "Rocco", "Sasha"]);
    expect(document.querySelector('[data-group="party p1"] .dot')).toBeTruthy();
    expect(document.querySelector('[data-member="rocco"] .dot')).toBeTruthy();
    expect(document.querySelector('[data-member="sasha"] .dot')).toBeNull();
    await fireEvent.click(screen.getByRole("tab", { name: "Ivo" }));
    expect(onscope).toHaveBeenCalledWith({ group: "solo ivo" });
    await fireEvent.click(screen.getByRole("button", { name: "Follow Play" }));
    expect(onfollow).toHaveBeenCalledWith(true);
    await fireEvent.click(screen.getByRole("button", { name: "Play ↗" }));
    expect(onplay).toHaveBeenCalledWith("rocco");
    await fireEvent.dblClick(screen.getByRole("tab", { name: "Sasha" }));
    expect(onplay).toHaveBeenCalledWith("sasha");
  });

  it("Damage follows Play when asked", () => {
    const c = client();
    render(Damage, { ...base(c), scope: { group: "party p1" }, follow: true });
    expect(c.requestFights).toHaveBeenCalledWith("nell", true, undefined);
    expect(screen.getByRole("tab", { name: "Nell" }).getAttribute("aria-selected")).toBe("true");
  });

  it("All asks every group's fights over the window and lines them up", async () => {
    const c = client();
    const onscope = vi.fn();
    const props = { ...base(c), scope: { group: "all" }, follow: false, when: "run" as const, onscope };
    const view = render(Damage, props);
    expect(c.requestFights).toHaveBeenCalledWith("rocco", true, undefined);
    expect(c.requestFights).toHaveBeenCalledWith("ivo", false, undefined);
    expect(c.requestFights).toHaveBeenCalledWith("nell", false, undefined);
    expect(c.requestStats).not.toHaveBeenCalled();
    await view.rerender({ ...props, fights: { [fightsKey("ivo", false)]: fights("ivo") } });
    expect(screen.getByText("Every group")).toBeTruthy();
    expect(document.querySelector('[data-overview="solo ivo"] [data-cell="per"]')?.textContent).toBe("100.0");
    expect(document.querySelector('[data-overview="solo ivo"] [data-cell="clear"]')?.textContent).toBe("1.8");
    expect(document.querySelector('[data-overview="party p1"] [data-cell="per"]')?.textContent).toBe("–");
    expect(document.querySelector('[data-overview="party p1"] .dot')).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Sasha" }));
    expect(onscope).toHaveBeenCalledWith({ group: "party p1", member: "sasha" });
  });

  it("Combat shows the chosen member, and on All each group since its members' resets", async () => {
    const c = client();
    const onscope = vi.fn();
    render(Combat, { ...base(c), details: {}, scope: { group: "party p1", member: "sasha" }, follow: false, onscope });
    expect(c.requestStats).toHaveBeenCalledWith("sasha");
    expect(screen.getByRole("tab", { name: "Sasha" }).getAttribute("aria-selected")).toBe("true");
    // No "Party" pill: Combat is one character at a time.
    expect(screen.queryByRole("tab", { name: "Party" })).toBeNull();
    cleanup();
    const c2 = client();
    const props = { ...base(c2), details: {}, scope: { group: "all" }, follow: false, window: "reset" as const };
    const view = render(Combat, props);
    // Every character's reset is asked for; no group's fights until its members' are in.
    for (const id of ["rocco", "sasha", "ivo", "nell"]) expect(c2.requestCombatDetail).toHaveBeenCalledWith(id, "reset");
    expect(c2.requestFights).not.toHaveBeenCalled();
    const detail = (session: string, since: string) => ({ type: "combat_detail" as const, session, window: "reset" as const, stats: { since } as never, hists: [] });
    await view.rerender({ ...props, details: { "ivo:reset": detail("ivo", "2026-12-18T09:00:00Z") } });
    expect(c2.requestFights).toHaveBeenCalledWith("ivo", false, "2026-12-18T09:00:00Z");
    expect(c2.requestFights).not.toHaveBeenCalledWith("rocco", true, expect.anything());
  });
});
