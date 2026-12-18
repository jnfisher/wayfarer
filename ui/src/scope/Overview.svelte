<script lang="ts">
  // The overview on "All" (Damage and Combat): each party and each character in no party side
  // by side, their damage per round, rounds to clear a room, fights and exp per hour over the
  // view's window, the members beneath. A name shows that group; "Play ↗" shows it in Play.
  // It asks the brain for each group's fights itself; App keeps the answers.
  import { untrack } from "svelte";
  import { fightsKey, unitShort, whole, type FightsMessage, type Units } from "../lib/damage";
  import type { GatewayClient } from "../lib/gateway";
  import { overviewAsk, overviewRows, overviewTotal, type Scope, type ScopeGroup } from "../lib/scope";
  import { rate } from "../lib/shell";
  import type { Names } from "../lib/parties";
  import type { CharacterState } from "../proto";

  let {
    groups,
    characters,
    names,
    client,
    fights,
    live,
    units,
    windowLabel,
    sinceOf,
    everyMs,
    onscope,
    onplay,
  }: {
    groups: ScopeGroup[];
    characters: Record<string, CharacterState> | null;
    names: Names;
    client: GatewayClient;
    fights: Record<string, FightsMessage>;
    live: boolean;
    units: Units;
    /** `this run`, `last hour`…, for the header. */
    windowLabel: string;
    /** The window's start for a group: undefined for every fight kept, null while not known. */
    sinceOf: (g: ScopeGroup, now: number) => string | undefined | null;
    /** How often to ask again. */
    everyMs: number;
    onscope: (s: Scope) => void;
    onplay: (id: string) => void;
  } = $props();

  const isLive = $derived(live);
  /** The starts asked for by key, the last few: "Last 10 min" asks a new one every time. */
  const KEPT = 4;
  let asked = $state<Record<string, string[]>>({});
  // As a string, so a snapshot that changes no group asks nothing again.
  const groupKey = $derived(groups.map((g) => `${g.key}=${g.members.join(",")}`).join(";"));
  $effect(() => {
    void groupKey;
    const of = sinceOf;
    const gs = untrack(() => groups);
    if (!isLive || gs.length === 0) return;
    const ask = () => {
      const now = Date.now();
      const next = { ...untrack(() => asked) };
      for (const g of gs) {
        const since = of(g, now);
        if (since === null) continue;
        const { session, party } = overviewAsk(g);
        const k = fightsKey(session, party);
        next[k] = [...(next[k] ?? []).filter((s) => s !== (since ?? "")), since ?? ""].slice(-KEPT);
        client.requestFights(session, party, since);
      }
      asked = next;
    };
    untrack(ask);
    const timer = setInterval(ask, everyMs);
    return () => clearInterval(timer);
  });

  const answers = $derived(
    groups.map((g) => {
      const { session, party } = overviewAsk(g);
      const k = fightsKey(session, party);
      const f = fights[k];
      return f && (asked[k] ?? []).includes(f.since ?? "") ? f : undefined;
    }),
  );
  const rows = $derived(overviewRows(groups, answers, characters, units, names));
  const total = $derived(overviewTotal(rows));
  const u = $derived(unitShort(units));
  const num = (n: number | undefined, digits = 0) => (n === undefined ? "–" : digits ? n.toFixed(digits) : whole(n));
</script>

<section class="panel overview" aria-label="Every group">
  <header>
    <span class="title">Every group</span>
    <span class="dim">{windowLabel} · damage per {units === "round" ? "round" : "second"} of fighting</span>
  </header>
  {#if groups.length === 0}
    <p class="empty">No characters.</p>
  {:else}
    <table>
      <thead>
        <tr>
          <th class="l">Group</th>
          <th class="bar-h">Damage / {u}</th>
          <th></th>
          <th title="Rounds a fight took on average">Rounds to clear</th>
          <th>Fights</th>
          <th title="The members' runs: exp per hour since Start">Exp / h</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#each rows as r (r.key)}
          <tr class="group" data-overview={r.key}>
            <td class="l">
              {#if r.inCombat}<span class="dot" aria-label="fighting now" title="Fighting now"></span>{/if}
              <button class="link" title="Show this group" onclick={() => onscope({ group: r.key })}>{r.label}</button>
            </td>
            <td class="track-cell"><span class="track"><span class="bar" style:width="{r.width * 100}%"></span></span></td>
            <td data-cell="per">{num(r.per, 1)}</td>
            <td data-cell="clear">{num(r.roundsToClear, 1)}</td>
            <td data-cell="fights">{num(r.fights)}</td>
            <td data-cell="exp">{rate(r.expPerHour)}</td>
            <td><button class="small-btn" title="Show {names[r.leader] ?? r.leader} in Play" onclick={() => onplay(r.leader)}>Play ↗</button></td>
          </tr>
          {#if r.party}
            {#each r.members as m (m.id)}
              <tr class="member" data-overview-member={m.id}>
                <td class="l">
                  {#if m.inCombat}<span class="dot" aria-label="fighting now" title="Fighting now"></span>{/if}
                  <button class="link" title="Show this member" onclick={() => onscope({ group: r.key, member: m.id })}>{m.name}</button>
                </td>
                <td class="track-cell"><span class="track thin"><span class="bar" style:width="{r.width * m.share * 100}%"></span></span></td>
                <td>{r.fights === undefined ? "–" : m.per.toFixed(1)}</td>
                <td class="dim" colspan="3">{r.fights === undefined ? "" : `${Math.round(m.share * 100)}% of the party's`}</td>
                <td><button class="small-btn" title="Show {m.name} in Play" onclick={() => onplay(m.id)}>Play ↗</button></td>
              </tr>
            {/each}
          {/if}
        {/each}
      </tbody>
      {#if rows.length > 1}
        <tfoot>
          <tr data-overview="total">
            <td class="l" title="The groups fight apart, so their damage per round adds up">Together</td>
            <td></td>
            <td>{num(total.per, 1)}</td>
            <td>{num(total.roundsToClear, 1)}</td>
            <td>{whole(total.fights)}</td>
            <td>{rate(total.expPerHour)}</td>
            <td></td>
          </tr>
        </tfoot>
      {/if}
    </table>
  {/if}
</section>

<style>
  .overview header {
    display: flex;
    gap: 8px;
    align-items: baseline;
    flex-wrap: wrap;
    margin-bottom: 6px;
  }
  .title {
    font-weight: 600;
    color: var(--text-strong);
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th {
    font-weight: 400;
    color: var(--text-dim);
    font-size: var(--size-small);
    text-align: right;
    padding: 2px 6px;
    border-bottom: var(--border-panel) var(--line);
    white-space: nowrap;
  }
  td {
    text-align: right;
    padding: 4px 6px;
    font-family: var(--font-mono);
    white-space: nowrap;
  }
  tr.group td {
    border-top: var(--border-panel) var(--line);
    font-weight: 600;
  }
  tr.member td {
    font-size: var(--size-small);
    padding-top: 1px;
    padding-bottom: 1px;
  }
  tr.member td.l {
    padding-left: 22px;
  }
  tfoot td {
    border-top: var(--border-panel) var(--line-strong, var(--line));
    color: var(--text-strong);
  }
  .l {
    text-align: left;
    font-family: var(--font-ui);
  }
  .bar-h {
    text-align: left;
  }
  .track-cell {
    width: 40%;
  }
  .track {
    display: block;
    height: 10px;
    background: var(--surface-inset);
    border-radius: var(--radius-small);
    overflow: hidden;
  }
  .track.thin {
    height: 5px;
  }
  .bar {
    display: block;
    height: 100%;
    background: var(--game-lightcyan);
  }
  .dot {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: var(--radius-small);
    background: var(--state-fighting);
    margin-right: 6px;
    vertical-align: middle;
  }
  button.link {
    background: none;
    border: none;
    padding: 0;
    font: inherit;
    color: var(--accent);
    cursor: pointer;
    text-align: left;
  }
  .small-btn {
    font: inherit;
    font-size: var(--size-small);
    font-weight: 400;
    color: var(--text-on-raised);
    background: var(--surface-raised);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    padding: 1px 8px;
    cursor: pointer;
  }
  .empty {
    color: var(--text-dim);
  }
</style>
