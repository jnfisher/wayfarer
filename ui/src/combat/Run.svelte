<script lang="ts">
  // The run (C-173), as today's stats tab shows it: exp per hour, kills, deaths, flees, rests
  // and exp gained, the exp line, where the time went and how efficient the run is, the coins
  // stashed and where, and the last runs.
  import {
    age,
    count,
    duration,
    efficiency,
    sparkline,
    stashLines,
    startedAt,
    timeLines,
    timeTitle,
    type Stats,
  } from "../lib/stats";
  import type { RunStats } from "../proto";

  let {
    run,
    stats,
    onreset,
    onrefresh,
  }: {
    run: RunStats | undefined;
    stats: Stats | undefined;
    /** End this run and start a new one at zero. */
    onreset: () => void;
    /** Ask the brain for the numbers now rather than at the next minute. */
    onrefresh: () => void;
  } = $props();

  const spark = $derived(stats ? sparkline(stats.samples) : "");
  const time = $derived(run ? stats?.time : undefined);
  const times = $derived(time ? timeLines(time) : []);
  const stash = $derived(run ? stashLines(stats?.stashed) : undefined);
  const eff = $derived(
    time && run ? efficiency(time, run.kills, run.exp_gained, (Date.now() - Date.parse(run.run_started_at)) / 1000) : undefined,
  );
  const BIG: { key: "exp_per_hour" | "exp_gained" | "kills" | "deaths" | "flees" | "rests"; label: string }[] = [
    { key: "exp_per_hour", label: "exp / hour" },
    { key: "exp_gained", label: "exp gained" },
    { key: "kills", label: "kills" },
    { key: "deaths", label: "deaths" },
    { key: "flees", label: "flees" },
    { key: "rests", label: "rests" },
  ];
</script>

<section class="panel run" aria-label="The run">
  <header>
    <span class="title">The run</span>
    <span class="dim">
      {#if run}since {startedAt(run.run_started_at)} ({age(run.run_started_at)}){:else}no run{/if}
    </span>
    <span class="spacer"></span>
    <button
      class="small-btn"
      data-refresh="run"
      title="Ask the brain for these numbers now; they are asked for every minute anyway"
      onclick={onrefresh}>Refresh</button
    >
    {#if run}
      <button
        class="small-btn"
        data-reset="run"
        title="End this run and start a new one at zero. The old run stays in the list below; the combat numbers are kept."
        onclick={onreset}>Reset run</button
      >
    {/if}
  </header>
  {#if run}
    <div class="big">
      {#each BIG as b (b.key)}
        <div class="cell">
          <span class="n mono" data-stat={b.key}>{count(run[b.key])}</span>
          <span class="dim">{b.label}</span>
        </div>
      {/each}
    </div>
  {:else}
    <p class="empty">No run: Start the bot (F10) to begin one.</p>
  {/if}
  {#if spark}
    <div class="spark mono" title="exp over the newest run, a bar a minute" aria-label="exp over time">{spark}</div>
  {/if}
  {#if run}
    <div class="sub">Where the time went</div>
    {#if times.length > 0}
      <div class="tbar" aria-hidden="true">
        {#each times as l (l.kind)}
          <span class="seg {l.kind}" style:width="{l.share}%" title="{l.label} {l.pct}%"></span>
        {/each}
      </div>
      <div class="times">
        {#each times as l (l.kind)}
          <span data-time={l.kind} title={timeTitle(l.kind)}
            ><i class="seg {l.kind}"></i>{l.label} <b class="mono">{l.pct}%</b> <span class="mono dim">{duration(l.secs)}</span></span
          >
        {/each}
      </div>
      {#if eff}
        <div class="eff" data-eff="rates">
          {[eff.killsPerHour && `${eff.killsPerHour} kills/hr playing`, eff.expPerFightMinute && `${eff.expPerFightMinute} exp a minute fighting`]
            .filter(Boolean)
            .join(" · ")}
        </div>
        {#if eff.perKill}
          <div
            class="eff"
            data-eff="per-kill"
            title="Between kills: walking and waiting for the next monster. Long waits mean too few monsters here; long rests mean the fights are too hard."
          >
            per kill: {eff.perKill.fight} fighting · {eff.perKill.rest} resting · {eff.perKill.between} between kills
          </div>
        {/if}
        {#if eff.unseen}
          <div class="eff dim" data-eff="unseen">{eff.unseen} of the run not seen (the brain was not running)</div>
        {/if}
      {/if}
    {:else}
      <p class="empty">Nothing counted yet.</p>
    {/if}
    <div class="sub">Stashed</div>
    {#if stash}
      <div class="eff" data-stash="total" title="Coins the loop's stashes hid this run, as the game confirmed them">
        stashed this run: {stash.total}
      </div>
      {#each stash.rooms as r (r.room)}
        <div class="eff mono" data-stash-room={r.room}>in {r.room} {r.coins}</div>
      {/each}
    {:else}
      <div class="eff dim" data-stash="none">nothing stashed this run</div>
    {/if}
  {/if}
  <div class="sub">Last runs</div>
  <table>
    <thead>
      <tr>
        <th class="l">Started</th>
        <th class="l">Loop</th>
        <th>Min</th>
        <th>Exp / h</th>
        <th>Kills</th>
        <th>Deaths</th>
        <th>Flees</th>
      </tr>
    </thead>
    <tbody>
      {#each stats?.runs ?? [] as r (r.started_at)}
        <tr class:live={r.ended_at === undefined} data-run={r.started_at}>
          <td class="l">{startedAt(r.started_at)}</td>
          <td class="l" title={r.loop_id ?? "fight here"}>{r.loop_id ?? "here"}</td>
          <td>{r.minutes}</td>
          <td>{count(r.exp_per_hour)}</td>
          <td>{r.kills}</td>
          <td>{r.deaths}</td>
          <td>{r.flees}</td>
        </tr>
      {:else}
        <tr><td class="l dim" colspan="7">No runs yet.</td></tr>
      {/each}
    </tbody>
  </table>
</section>

<style>
  .big {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px 12px;
    margin-bottom: 6px;
  }
  .cell {
    display: flex;
    flex-direction: column;
  }
  .n {
    font-size: var(--size-large);
    color: var(--text-strong);
  }
  .spark {
    color: var(--state-exp);
    letter-spacing: 1px;
    overflow: hidden;
    white-space: nowrap;
  }
  .sub {
    margin: 10px 0 4px;
    font-weight: 600;
    color: var(--text-strong);
    font-size: var(--size-small);
  }
  .tbar {
    display: flex;
    height: 8px;
    border-radius: var(--radius-small);
    overflow: hidden;
    background: var(--surface-inset);
    margin-bottom: 4px;
  }
  .times {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 12px;
    font-size: var(--size-small);
  }
  .times i {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: 4px;
    border-radius: var(--radius-small);
  }
  .seg {
    height: 100%;
  }
  .seg.fight {
    background: var(--state-fighting);
  }
  .seg.flee {
    background: var(--state-fleeing);
  }
  .seg.rest {
    background: var(--state-resting);
  }
  .seg.walk {
    background: var(--game-darkgray);
  }
  .seg.upkeep {
    background: var(--state-loot);
  }
  .seg.wait {
    background: var(--line-strong);
  }
  .seg.paused {
    background: var(--state-paused);
  }
  .seg.away {
    background: var(--state-off);
  }
  .eff {
    font-size: var(--size-small);
    margin-top: 2px;
  }
  tr.live td {
    color: var(--state-running);
  }
</style>
