<script lang="ts">
  // A pane's header (C-167, docs/web-ui.md "Play"). First row: who and how they are (the state
  // dot, the name, class and level, the HP and mana bars, exp per hour), the party chip, Map,
  // Keys and ⋯. Second row: the pane's controls (C-168, "The pane's controls"): Off, Stay, the
  // route or Boss, exactly one lit, and the Combat and Flee when low switches; out of the realm
  // the connection's badge and Connect. Third row: the room and the narration line. The first
  // row carries the Reader or Terminal switch too (C-169, "Reader").
  import { paneControls, sendPane, type PaneMenuItem, type PaneSend } from "../lib/bot";
  import type { GatewayClient } from "../lib/gateway";
  import { classBadge } from "../lib/classes";
  import { chipFor, chipMenu, followingName, leavesFirst, partySessions, type Names } from "../lib/parties";
  import { fraction, paneChipText, showsMana, stateDot } from "../lib/panes";
  import { expText, rulesBadge } from "../lib/header";
  import { expPerHour, rate } from "../lib/shell";
  import { planRow, planTotals, type SpellPlan } from "../lib/spells";
  import type { PaneView } from "../lib/reader";
  import type { CharacterState, PartyStatus, SessionInfo } from "../proto";
  import PaneMenu from "./PaneMenu.svelte";
  import PaneControls from "./PaneControls.svelte";

  let {
    info,
    number,
    character,
    client,
    parties,
    names,
    plan,
    planRefusal,
    keys,
    alone,
    view,
    paused,
    onview,
    onkeys,
    onmap,
    onalone,
    onhide,
    onhelp,
    onroute,
    onsettings = () => {},
  }: {
    info: SessionInfo;
    /** The pane's place on screen, from 1: what `2:` and Alt+2 name. */
    number: number;
    /** What the brain knows of the character; null when no brain is attached. */
    character: CharacterState | null;
    client: GatewayClient;
    parties: PartyStatus[];
    names: Names;
    plan?: SpellPlan;
    planRefusal?: string;
    keys: boolean;
    /** Shown alone (Alt+Z). */
    alone: boolean;
    /** The body chosen: the terminal or Reader. */
    view: PaneView;
    /** Why Reader gives way to the terminal now, if it does. */
    paused: string | null;
    onview: (view: PaneView) => void;
    onkeys: () => void;
    onmap: () => void;
    onalone: () => void;
    /** Take the pane off screen (unticks it in the roster). */
    onhide: () => void;
    onhelp: () => void;
    /** Route… with no route: open the map on its loops and Go to box. */
    onroute: () => void;
    /** Settings…: the settings view on this character. */
    onsettings?: () => void;
  } = $props();

  const VIEWS: { view: PaneView; label: string; title: string }[] = [
    { view: "reader", label: "Reader", title: "The game as a page: rooms as cards, damage lined up on the right" },
    { view: "terminal", label: "Terminal", title: "The game's own screen: exactly what it sent" },
  ];

  const c = $derived(character);
  const badge = $derived(classBadge(c?.class));
  const hp = $derived(fraction(c?.hp, c?.hp_max));
  const hpTone = $derived(hp > 0.5 ? "health" : hp > 0.25 ? "warning" : "danger");
  const mana = $derived(fraction(c?.mana, c?.mana_max));
  const errand = $derived(c?.errand ?? undefined);
  const chip = $derived(chipFor(parties, info.id, names));
  const partyMenu = $derived(chipMenu(parties, info.id, names));
  const following = $derived(followingName(parties, info.id, names));
  const realm = $derived(info.state === "realm");
  // Every character is offered Sysop goto, as today's tile does: the protocol does not say which
  // characters are sysops.
  const row = $derived(
    paneControls(
      c?.bot,
      { session: info.id, sessions: partySessions(parties, info.id), follower: following !== null },
      { state: info.state, server: info.server, brain: c !== null },
      true,
      { errand, places: c?.places ?? [], following, alone },
    ),
  );
  /** Whether Buy spells can run: as the errands can (none under way). */
  const errandsFree = $derived(errand === undefined);

  /** Which menu is open: one at a time. */
  let open = $state<"party" | "more" | null>(null);
  /** The controls' Connect ▾ menu: opening it closes the header's, and the other way round. */
  let connectOpen = $state(false);
  let planOpen = $state(false);

  function toggle(menu: NonNullable<typeof open>, e: MouseEvent) {
    e.stopPropagation();
    open = open === menu ? null : menu;
    connectOpen = false;
  }

  function send(sends: PaneSend[]) {
    sendPane(client, sends, onroute);
  }

  function pick(item: PaneMenuItem, sends: PaneSend[]) {
    open = null;
    switch (item.kind) {
      case "spell_plan":
        planOpen = true;
        client.requestSpellPlan(info.id);
        return;
      case "alone":
        onalone();
        return;
      case "minimise":
        onhide();
        return;
      case "help":
        onhelp();
        return;
      case "settings":
        onsettings();
        return;
      default:
        send(sends);
    }
  }

  const num = (n: number | undefined) => (n === undefined ? "--" : String(n));
  /** The rule-set badge after class and level, as the old header had it (`1.20`). */
  const rules = $derived(c ? rulesBadge(c) : "");
</script>

<svelte:window
  onclick={() => (open = null)}
  onkeydown={(e) => {
    if (e.key === "Escape") open = null;
  }}
/>

<header>
  <div class="row first">
    <span class="who">
      <span class="dot" style:background="var({stateDot(info, c)})" title={info.state}></span>
      <span class="num" title="Pane {number}: {number}: before a line sends it here; Alt+{number} focuses it">{number}</span>
      <span class="name">{info.name}</span>
      {#if badge}
        <span class="cls" style:color={badge.bg} title={c?.class ?? ""}>{c?.class ?? ""} {num(c?.level)}</span>
      {:else if c?.level !== undefined}
        <span class="cls">L{c.level}</span>
      {/if}
      {#if rules}
        <span class="rules" title="The server plays the Quicksilver {rules} rules">{rules}</span>
      {/if}
      {#if c}
        <span class="bar {hpTone}" title="HP {num(c.hp)}/{num(c.hp_max)}"><span class="fill" style:width="{hp * 100}%"></span></span>
        <span class="nums">{num(c.hp)}/{num(c.hp_max)}</span>
        {#if showsMana(c)}
          <span class="bar mana" title="Mana {num(c.mana)}/{num(c.mana_max)}"
            ><span class="fill" style:width="{mana * 100}%"></span></span
          >
          <span class="nums mana">{num(c.mana)}/{num(c.mana_max)}</span>
        {/if}
        <span class="exp" title="Exp per hour for this run · total exp {expText(c)}"><b>{rate(expPerHour(c))}</b> exp/h</span>
      {/if}
    </span>
    {#if chip}
      <button
        class="chip {chip.tone}"
        title={chip.title}
        aria-label="Party: {chip.text}"
        aria-expanded={open === "party"}
        onclick={(e) => toggle("party", e)}>{paneChipText(parties, info.id, chip)}</button
      >
    {:else if partyMenu.length > 0 && c && realm}
      <button class="chip none" title="Join a party" aria-expanded={open === "party"} onclick={(e) => toggle("party", e)}
        >Party…</button
      >
    {/if}
    <div class="seg view" role="group" aria-label="Terminal or Reader">
      {#each VIEWS as v (v.view)}
        <span class="vseg" class:lit={view === v.view} class:paused={v.view === "reader" && view === "reader" && paused}>
          <button
            aria-pressed={view === v.view}
            title={v.view === "reader" && view === "reader" && paused ? paused : v.title}
            onclick={(e) => {
              e.stopPropagation();
              onview(v.view);
            }}>{v.label}</button
          >
        </span>
      {/each}
    </div>
    <button
      class="btn"
      title="Open the map of {info.name}'s surroundings (Alt+M)"
      onclick={(e) => {
        e.stopPropagation();
        onmap();
      }}>Map</button
    >
    <button
      class="btn keys"
      class:on={keys}
      aria-pressed={keys}
      title="Keys mode: every key typed goes straight to {info.name}'s game (Ctrl+K; Esc twice leaves)"
      onclick={(e) => {
        e.stopPropagation();
        onkeys();
      }}>Keys</button
    >
    <button class="btn" aria-label="More" aria-expanded={open === "more"} onclick={(e) => toggle("more", e)}>⋯</button>
  </div>
  <div class="row second">
    <PaneControls {row} onsend={send} bind:open={connectOpen} onopen={() => (open = null)} />
  </div>
  <div class="row third">
    <span class="room" title={c?.room_title ?? ""}>{c?.room_title ?? ""}</span>
    {#if row.kind === "bot"}
      <span class="narration {row.narration.tone}" title={row.narration.title}>{row.narration.text}</span>
      {#if row.errand}
        <span class="spacer"></span>
        <button
          class="btn cancel"
          title="Cancel the errand: {row.errand.text}"
          onclick={(e) => {
            e.stopPropagation();
            send(row.kind === "bot" ? (row.errand?.cancel ?? []) : []);
          }}>Cancel errand</button
        >
      {/if}
    {:else if row.kind === "connection" && c?.bot}
      <span class="narration off">The bot comes back when the character is back in the realm, with Flee when low off</span>
    {/if}
  </div>

  {#if open === "party" && partyMenu.length > 0}
    <ul class="menu" role="menu" aria-label="Party">
      {#each partyMenu as item (item.label)}
        <li role="none">
          <button
            role="menuitem"
            onclick={(e) => {
              e.stopPropagation();
              open = null;
              if (item.kind === "leave") client.leaveParty(info.id);
              else client.joinParty(info.id, item.party);
            }}>{item.label}</button
          >
        </li>
      {/each}
    </ul>
  {/if}
  {#if open === "more"}
    <PaneMenu items={row.menu} onpick={pick} />
  {/if}
</header>
{#if planOpen}
  <div class="plan" role="region" aria-label="Spell plan">
    <div class="head">
      <span>Spell plan</span>
      <button class="btn" aria-label="Close the spell plan" onclick={() => (planOpen = false)}>✕</button>
    </div>
    {#if !plan}
      <p>{planRefusal ?? "Asking the brain…"}</p>
    {:else}
      <ul>
        {#each plan.items as item (item.spell)}
          <li class:later={!item.usable} class:affordable={item.affordable}>{item.affordable ? "✓ " : "  "}{planRow(item)}</li>
        {/each}
      </ul>
      <p class="totals">{planTotals(plan)}</p>
      <button
        class="btn buy"
        disabled={!errandsFree || !plan.items.some((i) => i.usable)}
        title="{following ? `${leavesFirst(following)}. ` : ''}Withdraw from the Bank of Godfrey if the cash falls short, walk to the shops, buy what the money covers (the cheapest first) and read the scrolls"
        onclick={() => client.botControl(info.id, "buy_spells")}>Buy spells</button
      >
    {/if}
  </div>
{/if}

<style>
  header {
    position: relative;
    font-family: var(--font-ui);
    font-size: var(--size-text);
    color: var(--text);
    background: var(--surface-panel);
    border-bottom: var(--border-panel) var(--line);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    padding: 4px 8px;
    white-space: nowrap;
    overflow: hidden;
  }
  .row.second {
    flex-wrap: wrap;
    row-gap: 4px;
    padding-top: 0;
    gap: 6px;
  }
  .row.first > :global(*) {
    flex: none;
  }
  .row.first > .who {
    flex: 1 1 auto;
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    overflow: hidden;
  }
  .who > :global(*) {
    flex: none;
  }
  .row.third {
    gap: 10px;
    padding: 3px 8px;
    border-top: var(--border-panel) var(--line);
    background: var(--surface-inset);
  }
  .spacer {
    flex: 1;
    min-width: 0;
  }
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: var(--radius);
  }
  .num {
    color: var(--text-dim);
    font-family: var(--font-mono);
    font-size: var(--size-small);
  }
  .name {
    color: var(--text-strong);
    font-weight: 600;
  }
  .cls {
    color: var(--text-dim);
    font-size: var(--size-small);
  }
  .who > .bar {
    flex: 0 1 60px;
    min-width: 24px;
    height: 5px;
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
  .bar.mana .fill {
    background: var(--state-mana);
  }
  .nums {
    font-family: var(--font-mono);
    font-size: var(--size-small);
    color: var(--text-strong);
  }
  .nums.mana {
    color: var(--state-mana);
  }
  .rules {
    color: var(--accent);
    font-family: var(--font-mono);
    font-size: var(--size-small);
  }
  .exp {
    color: var(--text-dim);
    font-size: var(--size-small);
  }
  .exp b {
    font-family: var(--font-mono);
    color: var(--state-exp);
  }
  button {
    font: inherit;
    font-size: var(--size-small);
    color: var(--text);
    background: transparent;
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    padding: 1px 8px;
    cursor: pointer;
  }
  button:hover:not(:disabled) {
    background: var(--surface-hover);
  }
  button:disabled {
    color: var(--text-dim);
    cursor: default;
  }
  .btn.on,
  .btn.on:hover {
    color: var(--text-on-fill);
    background: var(--emphasis);
    border-color: var(--emphasis);
  }
  .chip {
    border-radius: var(--radius);
    max-width: 22ch;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .chip.leader {
    color: var(--emphasis);
  }
  .chip.follower {
    color: var(--state-party);
  }
  .chip.warn {
    color: var(--text-on-fill);
    background: var(--emphasis);
  }
  .chip.none {
    color: var(--text-dim);
  }
  /* Terminal or Reader: two segments in a frame, one lit. */
  .seg {
    display: inline-flex;
    flex: none;
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    overflow: hidden;
  }
  .vseg {
    display: inline-flex;
  }
  .vseg + .vseg {
    border-left: var(--border-panel) var(--line);
  }
  .vseg button {
    border: none;
    color: var(--text-dim);
  }
  .vseg.lit {
    background: var(--surface-hover);
  }
  .vseg.lit button {
    color: var(--accent);
  }
  .vseg.lit.paused button {
    color: var(--text-dim);
    text-decoration: line-through;
  }
  .room {
    flex: none;
    max-width: 45%;
    overflow: hidden;
    text-overflow: ellipsis;
    font-family: var(--font-display);
    font-variant: small-caps;
    color: var(--emphasis);
  }
  .narration {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: var(--size-small);
    color: var(--text);
  }
  .narration::before {
    content: "● ";
    color: var(--state-running);
  }
  .narration.off::before {
    color: var(--state-off);
  }
  .narration.paused::before {
    color: var(--state-paused);
  }
  .narration.route::before {
    color: var(--accent);
  }
  .narration.boss::before {
    color: var(--state-danger);
  }
  .narration.errand::before {
    color: var(--accent);
  }
  .btn.cancel {
    flex: none;
  }
  ul.menu {
    position: absolute;
    right: 8px;
    top: 100%;
    z-index: 20;
    min-width: 200px;
    margin: 0;
    padding: 4px;
    list-style: none;
    background: var(--surface-overlay);
    border: var(--border-panel) var(--line-strong);
    border-radius: var(--radius);
  }
  ul.menu button {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    width: 100%;
    text-align: left;
    border-color: transparent;
    font-size: var(--size-text);
  }
  .plan {
    max-height: 40%;
    overflow-y: auto;
    padding: 4px 8px;
    font-family: var(--font-ui);
    font-size: var(--size-small);
    color: var(--text);
    background: var(--surface-inset);
    border-bottom: var(--border-panel) var(--line);
  }
  .plan .head {
    display: flex;
    justify-content: space-between;
    color: var(--accent);
  }
  .plan ul {
    margin: 0;
    padding: 0;
    list-style: none;
    white-space: pre;
    font-family: var(--font-mono);
  }
  .plan li.later {
    color: var(--text-dim);
  }
  .plan li.affordable {
    color: var(--state-good);
  }
  .plan .totals {
    margin: 2px 0 0;
    color: var(--emphasis);
  }
  .plan .buy {
    color: var(--text-on-fill);
    background: var(--state-good);
  }
  .plan .buy:disabled {
    background: var(--state-off);
  }
</style>
