<script lang="ts">
  // One character's card in the Command view (C-170, docs/web-ui.md "Command"): the class
  // badge, the name (★ on a leader), class and level; the HP bar and numbers; the mana bar for
  // a class with mana; exp per hour and the time to the next level; the narration line; and the
  // small tags. An alert takes the card's edge and HP bar in its state's colour and says what
  // happened. The focused card carries the pane's controls under its narration (C-168).
  import type { PaneControls as Controls, PaneSend } from "../lib/bot";
  import { classBadge } from "../lib/classes";
  import { cardNarration, levelLine, type CardAlert, type CardSlot } from "../lib/command";
  import { fraction, showsMana } from "../lib/panes";
  import { expText, rulesBadge } from "../lib/header";
  import { expPerHour, rate } from "../lib/shell";
  import type { CharacterState } from "../proto";
  import PaneControls from "../play/PaneControls.svelte";

  let {
    slot,
    character,
    alert,
    focused,
    controls,
    onsend,
    onfocus,
    onplay,
  }: {
    slot: CardSlot;
    /** What the brain knows of the character; null with no brain attached. */
    character: CharacterState | null;
    alert: CardAlert | null;
    focused: boolean;
    /** The pane's controls, for the focused card only. */
    controls: Controls | null;
    onsend: (sends: PaneSend[]) => void;
    onfocus: () => void;
    /** A double click: Play on this character alone. */
    onplay: () => void;
  } = $props();

  const c = $derived(character);
  const info = $derived(slot.info);
  const badge = $derived(classBadge(c?.class));
  const hp = $derived(fraction(c?.hp, c?.hp_max));
  const hpTone = $derived(hp > 0.5 ? "health" : hp > 0.25 ? "warning" : "danger");
  const mana = $derived(fraction(c?.mana, c?.mana_max));
  const exp = $derived(expPerHour(c));
  const level = $derived(levelLine(c));
  const off = $derived(!c?.bot || c.bot.state === "stopped");
  const narration = $derived(alert?.text ?? cardNarration(info, c));
  const num = (n: number | undefined) => (n === undefined ? "--" : String(n));
  /** The rule-set badge after class and level, as the old header had it (`1.20`). */
  const rules = $derived(c ? rulesBadge(c) : "");
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<article
  class="card"
  class:focused
  class:apart={slot.apart !== null}
  class:alerted={alert !== null}
  class:gone={alert?.kind === "disconnected"}
  style:--edge={alert ? `var(${alert.token})` : null}
  data-session={info.id}
  aria-label="{info.name}{alert ? `: ${alert.label}` : ''}"
  title="Click to focus (Alt+{slot.index + 1}); double-click for Play on {info.name} alone"
  onclick={onfocus}
  ondblclick={onplay}
>
  <div class="head">
    {#if badge}
      <span class="badge" style:background={badge.bg} style:color={badge.fg} title={c?.class ?? ""}>{badge.glyph}</span>
    {:else}
      <span class="badge none" aria-hidden="true">?</span>
    {/if}
    <span class="who">
      <span class="name"
        >{info.name}{#if slot.leader}<span class="lead" title="Leads the party">★</span>{/if}</span
      >
      <span class="cls"
        >{c?.class ?? ""}{c?.level !== undefined ? ` ${c.level}` : ""}{#if rules}<span
            class="rules"
            title="The server plays the Quicksilver {rules} rules">{" " + rules}</span
          >{/if}</span
      >
    </span>
    <span class="num" title="Alt+{slot.index + 1}; {slot.index + 1}: on the input line">{slot.index + 1}</span>
  </div>

  {#if c}
    <div class="bar hp {hpTone}" title="HP {num(c.hp)}/{num(c.hp_max)}">
      <span class="fill" style:width="{hp * 100}%"></span>
    </div>
    <div class="nums"><span>HP</span><b>{num(c.hp)}/{num(c.hp_max)}</b></div>
    {#if showsMana(c)}
      <div class="bar mana" title="Mana {num(c.mana)}/{num(c.mana_max)}">
        <span class="fill" style:width="{mana * 100}%"></span>
      </div>
      <div class="nums mana"><span>Mana</span><b>{num(c.mana)}/{num(c.mana_max)}</b></div>
    {/if}
    <div class="exp">
      <span title="Exp per hour for this run"><b>{rate(exp)}</b> exp/h{exp === undefined && off ? " · bot off" : ""}</span>
      {#if level}<span class="level" title="The next level at this run's pace">{level}</span>{/if}
    </div>
    <div class="total" title="Total exp, and how far through the level">
      <span>Exp</span><b data-exp-total>{expText(c)}</b>
    </div>
  {/if}

  <p class="narration" title={c?.bot?.reason ?? ""}>{narration}</p>

  {#if alert}
    <p class="alert" role="status">● {alert.label}</p>
  {/if}
  {#if slot.apart !== null}
    <p class="where">↗ {slot.apart}</p>
  {/if}
  {#if slot.tags.length > 0}
    <p class="tags">
      {#each slot.tags as t (t.kind)}
        <span class="tag {t.kind}">{t.kind === "last" ? "→" : t.kind === "rank" ? "▪" : "◇"} {t.text}</span>
      {/each}
    </p>
  {/if}

  {#if focused && controls}
    <!-- A double click on a control is two clicks on it, not Play. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="controls" ondblclick={(e) => e.stopPropagation()}>
      <PaneControls row={controls} {onsend} />
    </div>
  {/if}
</article>

<style>
  .card {
    position: relative;
    /* A width of its own, so a frame's width does not follow its cards' narration: six cards
       fit one row at 1440 wide. */
    width: 190px;
    flex: 1 1 190px;
    min-width: 160px;
    max-width: 260px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 8px 10px;
    font-family: var(--font-ui);
    font-size: var(--size-small);
    color: var(--text);
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    cursor: pointer;
    user-select: none;
  }
  .card:hover {
    border-color: var(--line-strong);
  }
  .card.focused {
    border-color: var(--line-focus);
    box-shadow: 0 0 0 1px var(--line-focus);
  }
  .card.apart {
    border-style: dashed;
  }
  .card.alerted {
    border-color: var(--edge);
    box-shadow: inset 3px 0 0 var(--edge);
  }
  .card.alerted.focused {
    box-shadow:
      inset 3px 0 0 var(--edge),
      0 0 0 1px var(--line-focus);
  }
  .card.gone {
    border-style: dashed;
  }
  .card.gone > :not(.alert):not(.narration):not(.controls) {
    opacity: 0.55;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .badge {
    flex: none;
    display: inline-grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: var(--radius);
    font-family: var(--font-terminal);
    font-size: var(--size-text);
  }
  .badge.none {
    color: var(--text-dim);
    border: var(--border-panel) var(--line);
  }
  .who {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.2;
  }
  .name {
    color: var(--text-strong);
    font-size: var(--size-text);
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lead {
    margin-left: 4px;
    color: var(--emphasis);
  }
  .cls,
  .num {
    color: var(--text-dim);
  }
  .num {
    align-self: flex-start;
    font-family: var(--font-mono);
  }
  .bar {
    height: 5px;
    margin-top: 3px;
    background: var(--surface-inset);
    border-radius: var(--radius-small);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    /* The bars move to their new length; nothing blinks or pulses (John, 2026-12-15). */
    transition: width 300ms ease;
  }
  .bar.health .fill {
    background: var(--state-health);
  }
  .bar.warning .fill {
    background: var(--state-warning);
  }
  .bar.danger .fill {
    background: var(--state-danger);
  }
  .card.alerted .bar.hp .fill {
    background: var(--edge);
  }
  .bar.mana .fill {
    background: var(--state-mana);
  }
  .nums {
    display: flex;
    justify-content: space-between;
    color: var(--text-dim);
  }
  .nums b {
    font-family: var(--font-mono);
    font-weight: 400;
    color: var(--text-strong);
  }
  .nums.mana b {
    color: var(--state-mana);
  }
  .exp {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    margin-top: 2px;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .exp b {
    font-family: var(--font-mono);
    color: var(--text-strong);
  }
  .rules {
    color: var(--accent);
    font-family: var(--font-mono);
  }
  .total {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .total b {
    font-family: var(--font-mono);
    font-weight: 400;
    color: var(--text-strong);
  }
  .level {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  p {
    margin: 0;
  }
  .narration {
    margin-top: 2px;
    color: var(--text);
    font-size: var(--size-small);
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .alert {
    color: var(--edge);
    font-weight: 600;
  }
  .where {
    color: var(--emphasis);
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 8px;
  }
  .tag {
    color: var(--info);
    white-space: nowrap;
  }
  .tag.last {
    color: var(--accent);
  }
  .tag.rank {
    color: var(--text-dim);
  }
  .controls {
    container: controls / inline-size;
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    margin-top: 4px;
    padding-top: 6px;
    border-top: var(--border-panel) var(--line);
  }
  /* In a card the switches follow the segments on the same line, or wrap under them. */
  .controls :global(.spacer) {
    display: none;
  }
</style>
