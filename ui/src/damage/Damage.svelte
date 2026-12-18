<script lang="ts">
  // The Damage view (C-172, docs/web-ui.md "Damage"): how the party fights, in rounds. Whose
  // (All, a party or a character in no party, or one member: the views' own choice, shared
  // with Combat and kept apart from Play's focus unless "Follow Play" is on, lib/scope.ts),
  // when (this fight, the last ten minutes, this run, for every pill) and the units (per round
  // or per second) across the top; the party meter, damage per round over time, the fights,
  // rounds to clear a room and where the time goes below; on All, every group side by side.
  // It asks the brain for the fights itself; App keeps the answers.
  import { untrack } from "svelte";
  import Meter from "./Meter.svelte";
  import OverTime from "./OverTime.svelte";
  import Fights from "./Fights.svelte";
  import Rounds from "./Rounds.svelte";
  import TimeGoes from "./TimeGoes.svelte";
  import GroupPills from "../scope/GroupPills.svelte";
  import MemberPills from "../scope/MemberPills.svelte";
  import Overview from "../scope/Overview.svelte";
  import {
    combatShare,
    fightsKey,
    fightsQuery,
    meter,
    meterInput,
    TEN_MINUTES_MS,
    timeGoes,
    timeSeries,
    UNITS,
    UNSEEN_NOTE,
    WHENS,
    type FightsMessage,
    type Units,
    type When,
  } from "../lib/damage";
  import type { GatewayClient } from "../lib/gateway";
  import type { Names } from "../lib/parties";
  import { ALL, damageSince, scopeGroups, shownScope, type Scope, type ScopeGroup } from "../lib/scope";
  import { STATS_REFRESH_MS, type Stats } from "../lib/stats";
  import type { CharacterState, PartyStatus, SessionInfo } from "../proto";

  let {
    sessions,
    parties,
    names,
    characters,
    focusedId,
    client,
    fights,
    stats,
    live,
    offline,
    scope = { group: ALL },
    follow = true,
    when = $bindable("run"),
    units = $bindable("round"),
    onscope = () => {},
    onfollow = () => {},
    onplay = () => {},
  }: {
    sessions: SessionInfo[];
    parties: PartyStatus[];
    names: Names;
    characters: Record<string, CharacterState> | null;
    /** Play's focused character: what "Follow Play" shows the group of. */
    focusedId: string | undefined;
    client: GatewayClient;
    /** The brain's last `fights` answers, by [`fightsKey`]. */
    fights: Record<string, FightsMessage>;
    stats: Record<string, Stats>;
    /** Connected with a brain attached: requests can go. */
    live: boolean;
    offline: string | null;
    /** The views' own choice (App keeps it, shared with Combat). */
    scope?: Scope;
    follow?: boolean;
    when?: When;
    units?: Units;
    /** A pill pressed: App keeps the choice and turns "Follow Play" off. */
    onscope?: (s: Scope) => void;
    onfollow?: (on: boolean) => void;
    /** Show a character in Play. */
    onplay?: (id: string) => void;
  } = $props();

  const groups = $derived(scopeGroups(sessions, parties, names));
  const sc = $derived(shownScope(scope, follow, groups, focusedId));
  const group = $derived<ScopeGroup | undefined>(groups.find((g) => g.key === sc.group));
  /** As a derived, so the effects below run again only when it changes. */
  const isLive = $derived(live);
  /** The group shown, a party of one for a character in none; none on All. */
  const party = $derived(group?.members ?? []);
  /** `party`, or one member's id. */
  const who = $derived(sc.member ?? "party");

  const askedSession = $derived(group ? (who === "party" ? group.leader : who) : undefined);
  const askedParty = $derived(who === "party");
  const key = $derived(askedSession ? fightsKey(askedSession, askedParty) : "");
  // As strings, so a snapshot or a party message that changes neither asks nothing again.
  const runStarts = $derived(
    (who === "party" ? party : [who]).map((id) => characters?.[id]?.run?.run_started_at ?? "").join(","),
  );
  /** The window's starts asked for under the current who and when, so an answer to an
   * earlier window is not shown as this one's. Only the last few: "Last 10 min" asks with a
   * new start every poll. */
  const SINCES_KEPT = 4;
  let sinces = new Set<string>();
  let since = $state<string | undefined>(undefined);
  let now = $state(Date.now());
  $effect(() => {
    const session = askedSession;
    const isParty = askedParty;
    const w = when;
    const starts = runStarts.split(",");
    sinces = new Set();
    if (!isLive || !session) return;
    const ask = () => {
      const t = Date.now();
      now = t;
      const q = fightsQuery(w, t, starts);
      sinces.add(q.since ?? "");
      if (sinces.size > SINCES_KEPT) sinces.delete(sinces.values().next().value ?? "");
      since = q.since;
      client.requestFights(session, isParty, q.since);
    };
    untrack(ask);
    const timer = setInterval(ask, w === "fight" ? 5_000 : 15_000);
    return () => clearInterval(timer);
  });
  // Each member's run time, for where the time goes.
  const memberKey = $derived((who === "party" ? party : [who]).join(","));
  const members = $derived(memberKey ? memberKey.split(",") : []);
  $effect(() => {
    const ids = memberKey ? memberKey.split(",") : [];
    if (!isLive || ids.length === 0) return;
    const ask = () => ids.forEach((id) => client.requestStats(id));
    untrack(ask);
    const timer = setInterval(ask, STATS_REFRESH_MS);
    return () => clearInterval(timer);
  });

  /** The answer for what is asked now; the last one kept while a newer is on its way. */
  let shown = $state.raw<FightsMessage | undefined>(undefined);
  $effect(() => {
    void key;
    void when;
    shown = undefined;
  });
  $effect(() => {
    const f = key ? fights[key] : undefined;
    if (f && sinces.has(f.since ?? "")) shown = f;
  });

  const m = $derived.by(() => {
    if (!shown) return undefined;
    const input = meterInput(shown, when);
    return meter(input.members, input.rounds, units, shown.round_ms, names);
  });
  const span = $derived.by(() => {
    if (!shown || !m) return "";
    if (when === "fight") {
      const f = meterInput(shown, when).fight;
      return f ? `${f.result === "under_way" ? "the fight going on" : "the last fight"}, ${f.held}` : "no fight in the last ten minutes";
    }
    const windowMs = when === "ten" ? TEN_MINUTES_MS : since ? now - Date.parse(since) : undefined;
    return combatShare(m.rounds, shown.round_ms, windowMs);
  });
  const series = $derived(shown ? timeSeries(shown, units, names) : undefined);
  const time = $derived(timeGoes(members.map((id) => stats[id]?.time)));
  /** Each group's window start on All, over its members' runs ("This fight" shows each
   * group's last ten minutes, as the view's lower half does). As a derived, so the overview
   * asks again when the window or a run changes. */
  const allRunStarts = $derived(Object.entries(characters ?? {}).map(([id, c]) => `${id}=${c?.run?.run_started_at ?? ""}`).join(","));
  const overviewSince = $derived.by(() => {
    const w = when;
    void allRunStarts;
    const cs = untrack(() => characters);
    return (g: ScopeGroup, now: number) => damageSince(w, now, g, cs);
  });
  const windowLabel = $derived(when === "run" ? (since ? "this run" : "every fight kept") : "last 10 min");
</script>

<div class="damage">
  <header class="top">
    <span class="name">Damage</span>
    <GroupPills
      {groups}
      scope={sc}
      {follow}
      {characters}
      {names}
      shownId={group ? (sc.member ?? group.leader) : undefined}
      {onscope}
      {onfollow}
      {onplay}
    />
    <span class="spacer"></span>
    <div class="seg" role="group" aria-label="Which fights">
      {#each WHENS as w (w.when)}
        <button class:on={when === w.when} aria-pressed={when === w.when} title={w.title} onclick={() => (when = w.when)}
          >{w.label}</button
        >
      {/each}
    </div>
    <div class="seg" role="group" aria-label="Units">
      {#each UNITS as u (u.units)}
        <button class:on={units === u.units} aria-pressed={units === u.units} title={u.title} onclick={() => (units = u.units)}
          >{u.label}</button
        >
      {/each}
    </div>
  </header>
  {#if group?.party}
    <MemberPills {group} selected={sc.member} withParty={true} {characters} {names} {onscope} {onplay} />
  {/if}

  {#if offline}
    <p class="empty">{offline}</p>
  {:else if groups.length === 0}
    <p class="empty">No character.</p>
  {:else if !live}
    <p class="empty">No brain attached: the fights are the brain's.</p>
  {:else if !group}
    <Overview
      {groups}
      {characters}
      {names}
      {client}
      {fights}
      {live}
      {units}
      windowLabel={when === "run" ? "this run" : "last 10 min"}
      sinceOf={overviewSince}
      everyMs={when === "fight" ? 5_000 : 15_000}
      {onscope}
      {onplay}
    />
    <p class="foot">{UNSEEN_NOTE}</p>
  {:else if !shown || !m || !series}
    <p class="empty">Asking the brain…</p>
  {:else}
    <div class="upper">
      <Meter {m} {units} {span} />
      <OverTime s={series} {units} />
    </div>
    <div class="lower">
      <Fights f={shown} {units} {names} window={windowLabel} />
      <div class="side">
        <Rounds f={shown} window={windowLabel} />
        <TimeGoes t={time} />
      </div>
    </div>
    <p class="foot">{UNSEEN_NOTE}</p>
  {/if}
</div>

<style>
  .damage {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: auto;
    background: var(--surface-page);
    color: var(--text);
    font-family: var(--font-ui);
    font-size: var(--size-text);
    padding: 8px 12px;
    gap: 10px;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .name {
    font-family: var(--font-display);
    font-weight: 700;
    letter-spacing: 0.06em;
    font-size: 18px;
    color: var(--emphasis);
  }
  .seg {
    display: flex;
    padding: 2px;
    gap: 2px;
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
  }
  .seg button {
    background: none;
    border: none;
    color: var(--text);
    font: inherit;
    padding: 3px 10px;
    border-radius: var(--radius-small);
    cursor: pointer;
  }
  .seg button:hover {
    background: var(--surface-hover);
  }
  .seg button.on {
    background: var(--surface-raised);
    color: var(--text-strong);
    font-weight: 600;
  }
  .spacer {
    flex: 1;
  }
  .upper {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 10px;
  }
  .lower {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 380px;
    align-items: start;
    gap: 10px;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .damage :global(.panel) {
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    padding: 10px 12px;
    min-width: 0;
  }
  .damage :global(.dim) {
    color: var(--text-dim);
  }
  .damage :global(.spacer) {
    flex: 1;
  }
  .damage :global(.empty) {
    color: var(--text-dim);
    margin: 4px 0;
  }
  .foot {
    margin: 0;
    font-size: var(--size-small);
    color: var(--text-dim);
  }
  .empty {
    margin: 1em 0;
  }
</style>
