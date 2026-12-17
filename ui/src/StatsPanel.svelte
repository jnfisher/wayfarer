<script lang="ts">
  import {
    age,
    attackLines,
    combatLines,
    combatSummary,
    count,
    duration,
    efficiency,
    MIN_SAMPLE,
    perCent,
    sparkline,
    stashLines,
    startedAt,
    takenLine,
    timeLines,
    timeTitle,
    type Stats,
  } from "./lib/stats";
  import type { CharacterState, SessionInfo, StatsPart } from "./proto";

  interface Props {
    /** The focused tile's session, which the panel follows. */
    session: SessionInfo | undefined;
    /** The focused character's snapshot: its current `run`. */
    character: CharacterState | undefined;
    /** The brain's last `stats` for the session. */
    stats: Stats | undefined;
    attached: boolean | null;
    onrefresh: (session: string) => void;
    /** `run`: end the current run and start a new one at zero (the old one stays in the
     * history). `combat`: zero the combat numbers. Each section has its own reset. */
    onreset?: (session: string, only: StatsPart) => void;
    /** Open the combat zoom on the session (C-125). */
    onzoom?: (session: string) => void;
  }

  let { session, character, stats, attached, onrefresh, onreset = () => {}, onzoom = () => {} }: Props = $props();

  const run = $derived(character?.run);
  const combat = $derived(stats?.combat);
  const lines = $derived(combat ? combatLines(combat) : []);
  const attacks = $derived(combat ? attackLines(combat.attacks ?? []) : []);
  const spark = $derived(stats ? sparkline(stats.samples) : "");
  const time = $derived(run ? stats?.time : undefined);
  const times = $derived(time ? timeLines(time) : []);
  const stash = $derived(run ? stashLines(stats?.stashed) : undefined);
  const eff = $derived(
    time && run
      ? efficiency(time, run.kills, run.exp_gained, (Date.now() - Date.parse(run.run_started_at)) / 1000)
      : undefined,
  );
  const BIG: { key: "exp_per_hour" | "kills" | "deaths" | "flees" | "rests" | "exp_gained"; label: string }[] = [
    { key: "exp_per_hour", label: "exp/hr" },
    { key: "kills", label: "kills" },
    { key: "deaths", label: "deaths" },
    { key: "flees", label: "flees" },
    { key: "rests", label: "rests" },
    { key: "exp_gained", label: "exp" },
  ];
</script>

<div class="stats">
  {#if !session}
    <p class="dim">No character.</p>
  {:else if !attached}
    <p class="dim">No brain attached: no statistics.</p>
  {:else}
    <section class="current" aria-label="Current run">
      <div class="since">
        {#if run}run since {startedAt(run.run_started_at)} ({age(run.run_started_at)}){:else}no run{/if}
        {#if run}
          <button
            class="reset"
            data-reset="run"
            title="End this run and start a new one at zero. The old run stays in the list below; the combat numbers are kept."
            onclick={() => onreset(session.id, "run")}>reset</button
          >
        {/if}
      </div>
      {#if run}
        <div class="big">
          {#each BIG as b (b.key)}
            <div class="cell">
              <span class="n" data-stat={b.key}>{count(run[b.key])}</span>
              <span class="label">{b.label}</span>
            </div>
          {/each}
        </div>
      {:else}
        <div class="dim">No run: Start the bot (F10) to begin one.</div>
      {/if}
      {#if spark}
        <div class="spark" title="exp over the newest run, a bar a minute" aria-label="exp over time">{spark}</div>
      {/if}
    </section>
    {#if run}
      <section class="time" aria-label="Time">
        <div class="since" title="What the character did since the run started (or its reset), while the brain watched">
          where the time went
        </div>
        {#if times.length > 0}
          <div class="bar" aria-hidden="true">
            {#each times as l (l.kind)}
              <span class="seg {l.kind}" style:width="{l.share}%" title="{l.label} {l.pct}%"></span>
            {/each}
          </div>
          <div class="times" role="table" aria-label="Time spent">
            {#each times as l (l.kind)}
              <div class="row" role="row" data-time={l.kind} title={timeTitle(l.kind)}>
                <span class="swatch {l.kind}"></span><span class="t-label">{l.label}</span><span class="c-num"
                  >{l.pct}%</span
                ><span class="t-dur">{duration(l.secs)}</span>
              </div>
            {/each}
          </div>
          {#if eff}
            <div class="eff" data-eff="rates">
              {[
                eff.killsPerHour && `${eff.killsPerHour} kills/hr playing`,
                eff.expPerFightMinute && `${eff.expPerFightMinute} exp a minute fighting`,
              ]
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
              <div class="dim-line" data-eff="unseen">{eff.unseen} of the run not seen (the brain was not running)</div>
            {/if}
          {/if}
        {:else}
          <div class="dim-line">Nothing counted yet.</div>
        {/if}
      </section>
    {/if}
    {#if run}
      <section class="stash" aria-label="Stashed">
        {#if stash}
          <div class="eff" data-stash="total" title="Coins the loop's stashes hid this run, as the game confirmed them">
            stashed this run: {stash.total}
          </div>
          {#each stash.rooms as r (r.room)}
            <div class="row" data-stash-room={r.room}>
              <span class="s-room">in {r.room}</span><span>{r.coins}</span>
            </div>
          {/each}
        {:else}
          <div class="dim-line" data-stash="none">nothing stashed this run</div>
        {/if}
      </section>
    {/if}
    <section class="combat" aria-label="Combat">
      {#if combat}
        <div class="since" title="Kept until you press reset: across runs, stops and restarts">
          combat since {startedAt(combat.since)} ({age(combat.since)})
          <button
            class="reset"
            data-reset="combat"
            title="Zero the combat numbers. The run goes on."
            onclick={() => onreset(session.id, "combat")}>reset</button
          >
          <button
            class="reset"
            data-zoom
            title="Open the combat numbers full screen: histograms, each monster, the party side by side, the last hour or day"
            onclick={() => onzoom(session.id)}>zoom</button
          >
        </div>
        <div class="summary">
          {count(combat.swings)} swings · {perCent(combat.accuracy_per_mille)} accuracy · {perCent(combat.crit_rate_per_mille)} crits
        </div>
        <div class="table" role="table" aria-label="Combat numbers">
          <div class="row head" role="row">
            <span class="k"></span><span class="c-num">n</span><span class="c-num">%</span><span class="c-range">min-max</span><span class="c-num">avg</span>
          </div>
          {#each lines as l (l.label)}
            <div class="row" role="row" data-kind={l.label}>
              <span class="k">{l.label}</span><span class="c-num">{l.count}</span><span class="c-num">{l.share}</span><span class="c-range">{l.range}</span><span class="c-num">{l.avg}</span>{#if l.note}<span class="note">{l.note}</span>{/if}
            </div>
          {/each}
        </div>
        {#if attacks.length > 0}
          <div class="table attacks" role="table" aria-label="By attack">
            <div class="row head" role="row" title="Of the tries. A cast's miss is a resist or a failure.">
              <span class="a-k">by attack</span><span class="c-num">tries</span><span class="c-num">hit</span><span class="c-num">crit</span><span class="c-num">miss</span><span class="c-range">min-max</span><span class="c-num">avg</span>
            </div>
            {#each attacks as a (a.kind + a.label)}
              <div
                class="row"
                class:few={a.few}
                role="row"
                data-attack={a.label}
                title={a.few ? `Fewer than ${MIN_SAMPLE} tries: too few to go by` : undefined}
              >
                <span class="a-k">{a.label}</span><span class="c-num">{a.tries}</span><span class="c-num">{a.hit}</span><span class="c-num">{a.crit}</span><span class="c-num">{a.miss}</span><span class="c-range">{a.range}</span><span class="c-num">{a.avg}</span>{#if a.note}<span class="note">{a.note}</span>{/if}
              </div>
            {/each}
          </div>
        {/if}
        {#if combat.taken}
          <div class="taken" data-taken title="Monster blows at the character: deflected means the armour took it all">
            {takenLine(combat.taken)}
          </div>
        {/if}
        <div class="monsters">{combatSummary(combat)}</div>
      {:else}
        <div class="dim">No combat numbers since the last reset.</div>
      {/if}
    </section>
    <div class="tools">
      <span>last runs</span>
      <button onclick={() => onrefresh(session.id)}>refresh</button>
    </div>
    <div class="list" role="table" aria-label="Last runs">
      <div class="row head" role="row">
        <span class="c-start">started</span>
        <span class="c-loop">loop</span>
        <span class="c-num">min</span>
        <span class="c-num">exp/hr</span>
        <span class="c-num">kills</span>
        <span class="c-num">deaths</span>
        <span class="c-num">flees</span>
      </div>
      {#each stats?.runs ?? [] as r (r.started_at)}
        <div class="row" role="row" class:live={r.ended_at === undefined}>
          <span class="c-start">{startedAt(r.started_at)}</span>
          <span class="c-loop" title={r.loop_id ?? "fight here"}>{r.loop_id ?? "here"}</span>
          <span class="c-num">{r.minutes}</span>
          <span class="c-num">{count(r.exp_per_hour)}</span>
          <span class="c-num">{r.kills}</span>
          <span class="c-num">{r.deaths}</span>
          <span class="c-num">{r.flees}</span>
        </div>
      {:else}
        <div class="dim">No runs yet.</div>
      {/each}
    </div>
  {/if}
</div>

<style>
  /* The stats tab of the drawer (App.svelte). */
  .stats {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .dim {
    margin: 0;
    padding: 0 1ch;
    color: var(--text-dim);
  }
  .current {
    padding: 2px 1ch 4px;
    border-bottom: 1px solid var(--line);
  }
  .since {
    color: var(--text-dim);
  }
  .since .reset {
    margin-left: 0.5em;
  }
  .big {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 4px 1ch;
    margin: 4px 0;
  }
  .cell {
    display: flex;
    flex-direction: column;
  }
  .n {
    font-size: var(--size-large);
    line-height: var(--size-large);
    color: var(--emphasis);
  }
  .label {
    color: var(--text-dim);
  }
  .spark {
    color: var(--state-good);
    white-space: pre;
    overflow: hidden;
  }
  .tools {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1ch;
    padding: 2px 1ch;
  }
  button {
    font: inherit;
    line-height: var(--leading);
    padding: 0 1ch;
    color: var(--text-on-raised);
    background: var(--surface-raised);
    border: none;
    cursor: pointer;
    border-radius: var(--radius-small);
  }
  .combat,
  .stash,
  .time {
    padding: 2px 1ch 4px;
    border-bottom: 1px solid var(--line);
  }
  .time .bar {
    display: flex;
    height: 8px;
    margin: 2px 0 4px;
    background: var(--surface-inset);
  }
  .times {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    column-gap: 2ch;
  }
  .times .row {
    gap: 1ch;
  }
  .swatch {
    display: inline-block;
    width: 1ch;
    height: 1ch;
    align-self: center;
  }
  .t-label {
    flex: 1;
  }
  .t-dur {
    width: 8ch;
    text-align: right;
    color: var(--text-dim);
  }
  .fight {
    background: var(--state-fighting);
  }
  .flee {
    background: var(--state-fleeing);
  }
  .rest {
    background: var(--state-resting);
  }
  .walk {
    background: var(--state-running);
  }
  .upkeep {
    background: var(--state-loot);
  }
  .wait {
    background: var(--text);
  }
  .paused {
    background: var(--state-off);
  }
  .away {
    background: var(--line);
  }
  .eff {
    color: var(--emphasis);
  }
  .dim-line {
    color: var(--text-dim);
  }
  .combat .dim {
    padding: 0;
  }
  .summary {
    color: var(--emphasis);
  }
  .table .k {
    width: 6ch;
  }
  .attacks {
    margin-top: 4px;
  }
  .a-k {
    width: 12ch;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .taken {
    color: var(--state-danger);
  }
  .row.few {
    color: var(--text-dim);
  }
  .s-room {
    width: 12ch;
    color: var(--text-dim);
  }
  .c-range {
    width: 9ch;
    text-align: right;
  }
  .note {
    color: var(--text-dim);
  }
  .monsters {
    color: var(--text-dim);
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 0 1ch;
  }
  .row {
    display: flex;
    gap: 1ch;
    white-space: pre;
  }
  .row.head {
    color: var(--line);
  }
  .row.live {
    color: var(--accent);
  }
  .c-start {
    width: 11ch;
  }
  .c-loop {
    flex: 1;
    min-width: 4ch;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .c-num {
    width: 6ch;
    text-align: right;
  }
</style>
