<script lang="ts">
  // The fights (C-172): the one-round fights grouped by what the room held, worth damage per
  // kill and overkill rather than a rate; and the longer fights as rows.
  import {
    ABOUT_TITLE,
    groupLines,
    longerLines,
    oneRoundSummary,
    whole,
    type FightsMessage,
    type Units,
  } from "../lib/damage";

  let { f, units, names, window }: { f: FightsMessage; units: Units; names: Record<string, string>; window: string } =
    $props();

  const groups = $derived(groupLines(f.one_round, names));
  const longer = $derived(longerLines(f.longer_rows, units, f.round_ms, names));
  const u = $derived(units === "round" ? "Per round" : "Per second");
</script>

<section class="panel fights" aria-label="Fights">
  <header>
    <span class="title">One-round fights</span>
    <span class="mono dim">{oneRoundSummary(f)}</span>
    <span class="dim">{window} · grouped by what was in the room; their worth is damage per kill and overkill, not a rate</span>
  </header>
  {#if groups.length === 0}
    <p class="empty">No fights yet.</p>
  {:else}
    <table>
      <thead>
        <tr>
          <th class="l">Room held</th>
          <th>Times</th>
          <th title="Damage per fight">Damage</th>
          <th title="Damage per kill">Per kill</th>
          <th title="Damage beyond the hit points the monster had left, of the damage">Overkill</th>
          <th class="l">Opened by</th>
          <th title="Exp per fight">Exp each</th>
        </tr>
      </thead>
      <tbody>
        {#each groups as g, i (`${i} ${g.held}`)}
          <tr>
            <td class="l">{g.held}</td>
            <td>{g.times}</td>
            <td>{whole(g.damage)}</td>
            <td>{whole(g.perKill)}</td>
            <td class="ok" title={g.overkill?.title ?? "Not known: an area spell, two of a name, or no hit points in the pack"}>
              {#if g.overkill}{g.overkill.about ? "about " : ""}{g.overkill.pct}%{:else}<span class="dim">–</span>{/if}
            </td>
            <td class="l">
              {#if g.opener}<b class="who">{g.opener.name}</b> {g.opener.what}{/if}
            </td>
            <td>{whole(g.expEach)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}

  <header class="second">
    <span class="title">Longer fights</span>
    <span class="mono dim">{f.longer > 0 ? `${f.longer} · avg ${(f.longer_rounds_tenths / 10).toFixed(1)} rounds` : "0"}</span>
    {#if f.longer > f.longer_rows.length}<span class="dim">the newest {f.longer_rows.length}</span>{/if}
  </header>
  {#if longer.length === 0}
    <p class="empty">No fights of two rounds or more yet.</p>
  {:else}
    <table>
      <thead>
        <tr>
          <th class="l">Start</th>
          <th class="l">Against</th>
          <th>Rounds</th>
          <th>{u}</th>
          <th class="l" title="The member that did the most, and its damage per {units}">Top</th>
          <th>Taken</th>
          <th class="l">Result</th>
        </tr>
      </thead>
      <tbody>
        {#each longer as r (r.key)}
          <tr>
            <td class="l mono dim">{r.at}</td>
            <td class="l">{r.held}</td>
            <td>{r.rounds}</td>
            <td class="strong">
              {whole(r.per)}{#if r.about !== undefined}<span class="about" title={ABOUT_TITLE}>about {whole(r.about)}</span>{/if}
            </td>
            <td class="l">{#if r.top}<b class="who">{r.top.name}</b> {whole(r.top.per)}{/if}</td>
            <td>{whole(r.taken)}</td>
            <td class="l {r.tone}">{r.result}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  .fights {
    overflow: auto;
  }
  header {
    display: flex;
    gap: 8px;
    align-items: baseline;
    flex-wrap: wrap;
    margin-bottom: 6px;
  }
  header.second {
    margin-top: 14px;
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
  }
  td {
    text-align: right;
    padding: 4px 6px;
    font-family: var(--font-mono);
    border-bottom: var(--border-panel) var(--line);
    white-space: nowrap;
  }
  .l {
    text-align: left;
  }
  td.l:not(.mono) {
    font-family: var(--font-ui);
  }
  .who {
    color: var(--accent);
    font-weight: 600;
  }
  .ok {
    color: var(--state-warning);
  }
  .strong {
    color: var(--text-strong);
  }
  .about {
    margin-left: 4px;
    color: var(--text-dim);
    font-size: var(--size-small);
    text-decoration: underline dotted;
  }
  .good {
    color: var(--state-good);
  }
  .warn {
    color: var(--state-warning);
  }
  .bad {
    color: var(--state-danger);
  }
  .dim {
    color: var(--text-dim);
  }
  .mono {
    font-family: var(--font-mono);
  }
</style>
