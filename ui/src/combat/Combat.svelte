<script lang="ts">
  // The Combat view (C-173, docs/web-ui.md "Combat"): one character's fighting, the one
  // chosen in the pills (All, a party or a character in no party, then a member: the views'
  // own choice, shared with Damage and kept apart from Play's focus unless "Follow Play" is
  // on, lib/scope.ts); on All, every group side by side over the window. Its sources as
  // rows (a spell's casts, lines, mana and damage per mana beside a sword's swings), its damage
  // by element, what it took and from whom, each monster, a histogram, the run, the party side
  // by side and the MegaMud table, over a window (since reset, the last hour, the last day).
  // It asks the brain itself; App keeps the answers.
  import { untrack } from "svelte";
  import { fitText } from "../lib/fit";
  import Sources from "./Sources.svelte";
  import Elements from "./Elements.svelte";
  import Taken from "./Taken.svelte";
  import Monsters from "./Monsters.svelte";
  import Hist from "./Hist.svelte";
  import Run from "./Run.svelte";
  import Party from "./Party.svelte";
  import Table from "./Table.svelte";
  import { elementTotals, headline, monsterRows, sourceRows } from "../lib/combat";
  import { detailKey, median, partyLine, WINDOWS, type CombatDetailMessage } from "../lib/combat-zoom";
  import { fightsKey, UNSEEN_NOTE, whole, type FightsMessage } from "../lib/damage";
  import type { GatewayClient } from "../lib/gateway";
  import type { Names } from "../lib/parties";
  import GroupPills from "../scope/GroupPills.svelte";
  import MemberPills from "../scope/MemberPills.svelte";
  import Overview from "../scope/Overview.svelte";
  import { ALL, combatCharacter, combatSince, scopeGroups, shownScope, type Scope, type ScopeGroup } from "../lib/scope";
  import { age, perCent, STATS_REFRESH_MS, startedAt, type Stats } from "../lib/stats";
  import type { CharacterState, CombatWindow, PartyStatus, SessionInfo } from "../proto";

  let {
    sessions,
    parties,
    names,
    characters,
    focusedId,
    client,
    details,
    fights,
    stats,
    live,
    offline,
    scope = { group: ALL },
    follow = true,
    window = $bindable("reset"),
    onscope = () => {},
    onfollow = () => {},
    onplay = () => {},
  }: {
    sessions: SessionInfo[];
    parties: PartyStatus[];
    names: Names;
    characters: Record<string, CharacterState> | null;
    /** Play's focused character: what "Follow Play" shows, and who a party shows first. */
    focusedId: string | undefined;
    client: GatewayClient;
    /** The brain's last `combat_detail` per session and window ({@link detailKey}). */
    details: Record<string, CombatDetailMessage>;
    /** The brain's last `fights` answers, by [`fightsKey`]. */
    fights: Record<string, FightsMessage>;
    stats: Record<string, Stats>;
    /** Connected with a brain attached: requests can go. */
    live: boolean;
    offline: string | null;
    /** The views' own choice (App keeps it, shared with Damage). */
    scope?: Scope;
    follow?: boolean;
    window?: CombatWindow;
    /** A pill pressed: App keeps the choice and turns "Follow Play" off. */
    onscope?: (s: Scope) => void;
    onfollow?: (on: boolean) => void;
    /** Show a character in Play. */
    onplay?: (id: string) => void;
  } = $props();

  const groups = $derived(scopeGroups(sessions, parties, names));
  const sc = $derived(shownScope(scope, follow, groups, focusedId));
  const group = $derived<ScopeGroup | undefined>(groups.find((g) => g.key === sc.group));
  /** The one character shown: the member chosen, else Play's focus in the group, else its
   * leader; none on All. */
  const shownId = $derived(combatCharacter(sc, groups, focusedId));

  const isLive = $derived(live);
  /** The group shown, a party of one for a character in none; on All, everyone, for the
   * overview's windows since each reset. */
  const party = $derived(group ? group.members : []);
  const asking = $derived(group ? party : window === "reset" ? groups.flatMap((g) => g.members) : []);
  const partyKey = $derived(asking.join(","));
  let chosenHist = $state<string | undefined>(undefined);

  // Every member's numbers for the window, asked again when it changes and every minute.
  $effect(() => {
    const ids = partyKey ? partyKey.split(",") : [];
    const w = window;
    if (!isLive || ids.length === 0) return;
    const ask = () => ids.forEach((id) => client.requestCombatDetail(id, w));
    untrack(ask);
    const timer = setInterval(ask, STATS_REFRESH_MS);
    return () => clearInterval(timer);
  });
  // The focused character's runs, when it changes, when a run starts or ends, and every minute.
  const runKey = $derived(shownId ? (characters?.[shownId]?.run?.run_started_at ?? "none") : "");
  $effect(() => {
    const id = shownId;
    void runKey;
    if (!isLive || !id) return;
    const ask = () => client.requestStats(id);
    untrack(ask);
    const timer = setInterval(ask, STATS_REFRESH_MS);
    return () => clearInterval(timer);
  });

  const detail = $derived(shownId ? details[detailKey(shownId, window)] : undefined);
  const c = $derived(detail?.stats);
  // The fights over the same window, for each monster's fights: asked from the window's true
  // start, again every minute.
  const since = $derived(c?.since);
  $effect(() => {
    const id = shownId;
    const s = since;
    if (!isLive || !id || !s) return;
    const ask = () => client.requestFights(id, false, s);
    untrack(ask);
    const timer = setInterval(ask, STATS_REFRESH_MS);
    return () => clearInterval(timer);
  });
  const fought = $derived.by(() => {
    const f = shownId ? fights[fightsKey(shownId, false)] : undefined;
    return f && since && f.since === since ? f : undefined;
  });

  const rows = $derived(sourceRows(c));
  const head = $derived(headline(c, rows));
  const els = $derived(elementTotals(c, rows));
  const monsters = $derived(monsterRows(c, fought));
  const roundMedian = $derived.by(() => {
    const h = detail?.hists.find((x) => x.kind === "round");
    return h ? median(h.values) : undefined;
  });
  const lines = $derived(party.map((id) => partyLine(id, names[id] ?? id, details[detailKey(id, window)]?.stats)));
  const fightsTitle = $derived(
    !fought
      ? "Fights it was in: not known yet (the fights record is asked for the same window)"
      : fought.longer_rows.length < fought.longer
        ? `Fights it was in, from the fights record: only the newest ${fought.longer_rows.length} of the ${fought.longer} longer fights are listed, so a count may be short (+)`
        : "Fights it was in, from the fights record over the same window",
  );
  /** Each group's window start on All: the last hour or day, or since the earliest of its
   * members' combat resets, once their numbers are in. As a derived, so the overview asks
   * again when the window or a reset changes. */
  const resetsKey = $derived(
    window === "reset" ? groups.flatMap((g) => g.members).map((id) => `${id}=${details[detailKey(id, "reset")]?.stats?.since ?? ""}`).join(",") : "",
  );
  const overviewSince = $derived.by(() => {
    const w = window;
    const known = Object.fromEntries(resetsKey.split(",").map((p) => p.split("=")));
    return (g: ScopeGroup, now: number) => combatSince(w, now, g.members.map((id) => known[id] || undefined));
  });
  const run = $derived(shownId ? characters?.[shownId]?.run : undefined);

  function reset(part: "run" | "combat") {
    if (!shownId) return;
    client.resetStats(shownId, part);
    if (part === "combat") client.requestCombatDetail(shownId, window);
    else client.requestStats(shownId);
  }

  /** Refresh: ask now for what the view otherwise asks every minute, for the focused character. */
  function refresh() {
    const id = shownId;
    if (!id) return;
    client.requestStats(id);
    client.requestCombatDetail(id, window);
    if (since) client.requestFights(id, false, since);
  }
</script>

<div class="combat">
  <header class="top">
    <span class="name">Combat</span>
    <GroupPills
      {groups}
      scope={sc}
      {follow}
      {characters}
      {names}
      {shownId}
      {onscope}
      {onfollow}
      {onplay}
    />
    <span class="spacer"></span>
    <div class="seg" role="group" aria-label="Window">
      {#each WINDOWS as w (w.window)}
        <button class:on={window === w.window} aria-pressed={window === w.window} title={w.title} onclick={() => (window = w.window)}
          >{w.label}</button
        >
      {/each}
    </div>
    {#if c}
      <span class="dim since" title="Since when the numbers run: later than asked when they were reset in the window">
        since {startedAt(c.since)} ({age(c.since)})
      </span>
      <button
        class="small-btn"
        data-reset="combat"
        title="Zero the combat numbers: press it after changing weapons or settings, starting a loop or a level-up. The run goes on."
        onclick={() => reset("combat")}>Reset combat</button
      >
    {/if}
  </header>
  {#if group?.party}
    <MemberPills {group} selected={shownId} withParty={false} {characters} {names} {onscope} {onplay} />
  {/if}

  {#if offline}
    <p class="empty">{offline}</p>
  {:else if groups.length === 0}
    <p class="empty">No character.</p>
  {:else if !live}
    <p class="empty">No brain attached: the combat numbers are the brain's.</p>
  {:else if !group || !shownId}
    <Overview
      {groups}
      {characters}
      {names}
      {client}
      {fights}
      {live}
      units="round"
      windowLabel={WINDOWS.find((w) => w.window === window)?.label ?? ""}
      sinceOf={overviewSince}
      everyMs={STATS_REFRESH_MS}
      {onscope}
      {onplay}
    />
    <p class="foot">{UNSEEN_NOTE}</p>
  {:else}
    {#if !detail}
      <p class="empty">Asking the brain…</p>
    {:else if !c}
      <p class="empty">Nothing counted in this window.</p>
    {:else}
      <div class="tiles">
        <div class="tile" data-tile="round">
          <span class="k">Damage / round</span>
          <b use:fitText>{head.perRound !== undefined ? head.perRound.toFixed(1) : "–"}</b>
          <span class="dim">{roundMedian !== undefined ? `median ${roundMedian} · ` : ""}{whole(head.rounds)} rounds</span>
        </div>
        <div class="tile" data-tile="damage">
          <span class="k">Damage</span>
          <b use:fitText>{whole(head.total)}</b>
          <span class="dim">seen; estimates apart</span>
        </div>
        <div class="tile" data-tile="spells">
          <span class="k">Spell share</span>
          <b use:fitText>{Math.round(head.spellShare * 100)}%</b>
          <span class="dim">casts, weapon spells, weaves</span>
        </div>
        <div class="tile" data-tile="mana">
          <span class="k">Damage / mana</span>
          <b use:fitText>{head.perMana !== undefined ? head.perMana.toFixed(2) : "–"}</b>
          <span class="dim">the spells with mana</span>
        </div>
        <div class="tile" data-tile="casts">
          <span class="k">Casts</span>
          <b use:fitText>{whole(head.casts)}</b>
          <span class="dim"
            >{head.castMiss !== undefined ? `${Math.round(head.castMiss * 100)}% failed or resisted` : "none tried"}</span
          >
        </div>
        <div class="tile" data-tile="swings">
          <span class="k">Swings</span>
          <b use:fitText>{whole(c.swings)}</b>
          <span class="dim">{perCent(c.accuracy_per_mille)} landed · {perCent(c.crit_rate_per_mille)} crit</span>
        </div>
        <div class="tile" data-tile="kills">
          <span class="k">Kills</span>
          <b use:fitText>{whole(head.kills)}</b>
          <span class="dim">{whole(head.spellKills)} by spell · {whole(c.flees)} fled</span>
        </div>
        <div class="tile" data-tile="taken">
          <span class="k">Taken</span>
          <b use:fitText>{whole(head.taken)}</b>
          <span class="dim">{c.lowest_hp !== undefined ? `lowest HP ${c.lowest_hp}` : "from monsters"}</span>
        </div>
      </div>

      <Sources {rows} total={head.total} onhist={(k) => (chosenHist = k)} />
      <div class="two">
        <Elements totals={els} />
        <Hist hists={detail.hists} bind:chosen={chosenHist} />
      </div>
      <div class="two">
        <Taken {c} />
        <Monsters rows={monsters} {fightsTitle} />
      </div>
    {/if}
    <div class="two">
      <Run {run} stats={stats[shownId]} onreset={() => reset("run")} onrefresh={refresh} />
      <div class="col">
        {#if party.length > 1}
          <Party {lines} current={shownId} onpick={(id) => onscope({ group: group?.key ?? ALL, member: id })} />
        {/if}
        {#if c}
          <Table {c} />
        {/if}
      </div>
    </div>
    <p class="foot">
      {UNSEEN_NOTE} An area spell's line shows the first monster's amount only; "about" counts it for every monster in the
      room.
    </p>
  {/if}
</div>

<style>
  .combat {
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
  .since {
    font-size: var(--size-small);
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 8px;
  }
  .tile {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    padding: 8px 10px;
    min-width: 0;
  }
  .tile .k {
    font-size: var(--size-small);
    color: var(--text-dim);
  }
  .tile b {
    font-family: var(--font-mono);
    /* Long values (a total in the millions) shrink to the tile's width: a mono digit is
       about 0.62em wide. */
    font-size: min(var(--size-large), calc(100cqi / (var(--chars, 1) * 0.62)));
    white-space: nowrap;
    color: var(--text-strong);
    font-weight: 600;
  }
  .tile .dim {
    font-size: var(--size-small);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .two {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    align-items: start;
    gap: 10px;
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }
  .foot {
    margin: 0;
    font-size: var(--size-small);
    color: var(--text-dim);
  }
  .spacer {
    flex: 1;
  }
  .combat :global(.panel) {
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    padding: 10px 12px;
    min-width: 0;
    overflow: auto;
  }
  .combat :global(.panel > header) {
    display: flex;
    gap: 8px;
    align-items: baseline;
    flex-wrap: wrap;
    margin-bottom: 6px;
  }
  .combat :global(.panel .title) {
    font-weight: 600;
    color: var(--text-strong);
  }
  .combat :global(.dim) {
    color: var(--text-dim);
  }
  .combat :global(.mono) {
    font-family: var(--font-mono);
  }
  .combat :global(.spacer) {
    flex: 1;
  }
  .combat :global(.empty) {
    color: var(--text-dim);
    margin: 4px 0;
  }
  .combat :global(.panel table) {
    width: 100%;
    border-collapse: collapse;
  }
  .combat :global(.panel th) {
    font-weight: 400;
    color: var(--text-dim);
    font-size: var(--size-small);
    text-align: right;
    padding: 2px 6px;
    border-bottom: var(--border-panel) var(--line);
    white-space: nowrap;
  }
  .combat :global(.panel td) {
    text-align: right;
    padding: 3px 6px;
    font-family: var(--font-mono);
    border-bottom: var(--border-panel) var(--line);
    white-space: nowrap;
  }
  .combat :global(.panel .l) {
    text-align: left;
  }
  .combat :global(.panel td.l) {
    font-family: var(--font-ui);
  }
  .combat :global(.about) {
    margin-left: 4px;
    color: var(--text-dim);
    font-size: var(--size-small);
    text-decoration: underline dotted;
  }
  .combat :global(button.link) {
    background: none;
    border: none;
    padding: 0;
    font: inherit;
    color: var(--accent);
    cursor: pointer;
    text-align: left;
  }
  .combat :global(.small-btn) {
    font: inherit;
    font-size: var(--size-small);
    color: var(--text-on-raised);
    background: var(--surface-raised);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    padding: 2px 8px;
    cursor: pointer;
  }
</style>
