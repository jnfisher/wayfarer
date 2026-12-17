<script lang="ts">
  // A pane's header (C-167, docs/web-ui.md "Play"). First row: who and how they are (the state
  // dot, the name, class and level, the HP and mana bars, exp per hour), the party chip, Map,
  // Keys and ⋯. Second row: today's bot controls from the functions the tile uses, until the
  // pane's own controls (C-168). Third row: the room and the narration line.
  import {
    RECOVER_TITLE,
    TOWNS,
    bossTitle,
    botButtons,
    combatTitle,
    errandItems,
    fleeTitle,
    hasRoute,
    linkButton,
    narrationLine,
    sysGotoTitle,
  } from "../lib/bot";
  import type { GatewayClient } from "../lib/gateway";
  import { classBadge } from "../lib/classes";
  import { chipFor, chipMenu, followerErrands, followingName, leavesFirst, partySessions, type Names } from "../lib/parties";
  import { fraction, paneChipText, showsMana, stateDot } from "../lib/panes";
  import { expPerHour, rate } from "../lib/shell";
  import { planRow, planTotals, type SpellPlan } from "../lib/spells";
  import type { BotAction, CharacterState, PartyStatus, SessionInfo } from "../proto";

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
    onkeys,
    onmap,
    onalone,
    onhide,
    onhelp,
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
    onkeys: () => void;
    onmap: () => void;
    onalone: () => void;
    /** Take the pane off screen (unticks it in the roster). */
    onhide: () => void;
    onhelp: () => void;
  } = $props();

  const c = $derived(character);
  const badge = $derived(classBadge(c?.class));
  const hp = $derived(fraction(c?.hp, c?.hp_max));
  const hpTone = $derived(hp > 0.5 ? "health" : hp > 0.25 ? "warning" : "danger");
  const mana = $derived(fraction(c?.mana, c?.mana_max));
  const buttons = $derived(botButtons(c?.bot));
  const route = $derived(hasRoute(c?.bot));
  const narration = $derived(narrationLine(c?.bot));
  const link = $derived(linkButton(info.state));
  const errand = $derived(c?.errand ?? undefined);
  const chip = $derived(chipFor(parties, info.id, names));
  const partyMenu = $derived(chipMenu(parties, info.id, names));
  const following = $derived(followingName(parties, info.id, names));
  const errands = $derived(followerErrands(errandItems(c?.bot, errand, c?.places ?? []), following));
  const inParty = $derived(parties.some((p) => p.party.leader === info.id || p.party.followers.includes(info.id)));
  const realm = $derived(info.state === "realm");

  /** Which menu is open: one at a time. */
  let open = $state<"party" | "errands" | "connect" | "more" | null>(null);
  let gotoOpen = $state(false);
  let planOpen = $state(false);

  function toggle(menu: NonNullable<typeof open>, e: MouseEvent) {
    e.stopPropagation();
    open = open === menu ? null : menu;
    gotoOpen = false;
  }

  /** A bot button's word beside its glyph. */
  function word(action: BotAction): string {
    switch (action) {
      case "start":
        return "Start";
      case "pause":
        return route ? "Pause" : "Off";
      case "resume":
        return "Resume";
      case "stop":
        return "Drop route";
      default:
        return action;
    }
  }

  const num = (n: number | undefined) => (n === undefined ? "--" : String(n));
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
      {#if c}
        <span class="bar {hpTone}" title="HP {num(c.hp)}/{num(c.hp_max)}"><span class="fill" style:width="{hp * 100}%"></span></span>
        <span class="nums">{num(c.hp)}/{num(c.hp_max)}</span>
        {#if showsMana(c)}
          <span class="bar mana" title="Mana {num(c.mana)}/{num(c.mana_max)}"
            ><span class="fill" style:width="{mana * 100}%"></span></span
          >
          <span class="nums mana">{num(c.mana)}/{num(c.mana_max)}</span>
        {/if}
        <span class="exp" title="Exp per hour for this run"><b>{rate(expPerHour(c))}</b> exp/h</span>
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
    {#if c?.bot && realm}
      {#each buttons as b (b.action)}
        <button
          class="btn bot {b.action}"
          title={b.title}
          aria-label="{b.action} the bot"
          onclick={(e) => {
            e.stopPropagation();
            client.botControl(info.id, b.action);
          }}>{b.label} {word(b.action)}</button
        >
      {/each}
      {@const boss = c.bot.boss_mode ?? false}
      <button
        class="btn boss"
        class:on={boss}
        aria-label="Boss fight mode"
        aria-pressed={boss}
        title={bossTitle(boss, inParty)}
        onclick={(e) => {
          e.stopPropagation();
          // The whole party goes into a boss fight together; Shift+click is this one only.
          for (const id of e.shiftKey ? [info.id] : partySessions(parties, info.id)) client.setBossMode(id, !boss);
        }}>☠ Boss</button
      >
      <span class="spacer"></span>
      {@const combat = !(c.bot.combat_off ?? false)}
      <button
        class="switch"
        class:on={combat}
        aria-label="Combat"
        aria-pressed={combat}
        title={combatTitle(combat, !combat && (c.bot.journey?.passive ?? false))}
        onclick={(e) => {
          e.stopPropagation();
          client.setCombat(info.id, !combat);
        }}><span class="knob"></span>Combat</button
      >
      {@const flee = (c.bot.flee_on ?? false) && !boss}
      <button
        class="switch"
        class:on={flee}
        aria-label="Fleeing"
        aria-pressed={flee}
        disabled={boss}
        title={fleeTitle(flee, boss)}
        onclick={(e) => {
          e.stopPropagation();
          client.setFlee(info.id, !flee);
        }}><span class="knob"></span>Flee when low</button
      >
    {:else}
      <span class="spacer"></span>
    {/if}
    {#if c && realm}
      <button class="btn" aria-label="Errands" aria-expanded={open === "errands"} title="Errands: pick up all, equip all, train, sysop goto…" onclick={(e) => toggle("errands", e)}
        >Errands ▾</button
      >
    {/if}
    {#if !realm}
      <span class="badge {info.state}" title={info.state}>{info.state}</span>
    {/if}
    {#if link}
      <button
        class="btn link {link.action}"
        title={link.title}
        onclick={(e) => {
          e.stopPropagation();
          client.sessionControl(info.id, link.action);
        }}>{link.label}</button
      >{#if link.action === "connect"}<button
          class="btn link more"
          aria-label="Connect options"
          aria-expanded={open === "connect"}
          title="Other ways to connect: recover a character nearly killed"
          onclick={(e) => toggle("connect", e)}>▾</button
        >{/if}
    {/if}
    {#if !c}
      <span class="dim">no brain</span>
    {/if}
  </div>
  <div class="row third">
    <span class="room" title={c?.room_title ?? ""}>{c?.room_title ?? ""}</span>
    {#if errand}
      <span class="narration errand" title="An errand: cancel it from Errands">{errand}</span>
    {:else if narration !== null}
      <span class="narration {c?.bot?.state}" title={c?.bot?.reason ?? ""}>{narration}</span>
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
  {#if open === "connect" && link?.action === "connect"}
    <ul class="menu" role="menu" aria-label="Connect options">
      <li role="none">
        <button
          role="menuitem"
          title={RECOVER_TITLE}
          onclick={(e) => {
            e.stopPropagation();
            open = null;
            client.recoverTo(info.id, "silvermere");
          }}>Connect and recover in Silvermere</button
        >
      </li>
    </ul>
  {/if}
  {#if open === "errands"}
    <ul class="menu" role="menu" aria-label="Errands">
      {#each errands as item (item.action)}
        <li role="none">
          <button
            role="menuitem"
            disabled={item.disabled}
            title={item.title}
            onclick={(e) => {
              e.stopPropagation();
              open = null;
              if (item.action === "spell_plan") {
                planOpen = true;
                client.requestSpellPlan(info.id);
              } else {
                client.botControl(info.id, item.action);
              }
            }}>{item.label}</button
          >
        </li>
      {/each}
      <li role="none">
        <button
          role="menuitem"
          aria-expanded={gotoOpen}
          title={sysGotoTitle(inParty)}
          onclick={(e) => {
            e.stopPropagation();
            gotoOpen = !gotoOpen;
          }}>{gotoOpen ? "Sysop goto ▾" : "Sysop goto ▸"}</button
        >
      </li>
      {#if gotoOpen}
        {#each TOWNS as t (t.town)}
          <li role="none">
            <button
              role="menuitem"
              class="town"
              title={sysGotoTitle(inParty)}
              onclick={(e) => {
                e.stopPropagation();
                open = null;
                gotoOpen = false;
                client.sysGoto(info.id, t.town);
              }}>{t.label}</button
            >
          </li>
        {/each}
      {/if}
    </ul>
  {/if}
  {#if open === "more"}
    <ul class="menu" role="menu" aria-label="More">
      <li role="none">
        <button
          role="menuitem"
          onclick={(e) => {
            e.stopPropagation();
            open = null;
            onalone();
          }}><span>{alone ? "Back to every pane" : "Show alone"}</span><kbd>Alt+Z</kbd></button
        >
      </li>
      <li role="none">
        <button
          role="menuitem"
          title="Untick {info.name} in the roster: it keeps playing, and its terminal keeps its scrollback"
          onclick={(e) => {
            e.stopPropagation();
            open = null;
            onhide();
          }}><span>Take off screen</span><kbd></kbd></button
        >
      </li>
      <li role="none">
        <button
          role="menuitem"
          onclick={(e) => {
            e.stopPropagation();
            open = null;
            onhelp();
          }}><span>Help</span><kbd>?</kbd></button
        >
      </li>
    </ul>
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
        disabled={errands[0]?.disabled !== false || !plan.items.some((i) => i.usable)}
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
  .bot.start,
  .bot.resume {
    color: var(--state-running);
  }
  .bot.stop {
    color: var(--state-danger);
  }
  .boss.on,
  .boss.on:hover {
    color: var(--text-on-fill);
    background: var(--state-danger);
    border-color: var(--state-danger);
  }
  .switch {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border-color: transparent;
    color: var(--text-dim);
  }
  .switch.on {
    color: var(--text-strong);
  }
  .knob {
    position: relative;
    width: 22px;
    height: 12px;
    border-radius: var(--radius);
    background: var(--state-off);
    transition: background 300ms ease;
  }
  .knob::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 8px;
    height: 8px;
    border-radius: var(--radius);
    background: var(--text-strong);
    transition: left 300ms ease;
  }
  .switch.on .knob {
    background: var(--state-good);
  }
  .switch.on .knob::after {
    left: 12px;
  }
  .badge {
    font-size: var(--size-small);
    padding: 0 6px;
    border-radius: var(--radius-small);
    color: var(--text-on-fill);
    background: var(--state-off);
  }
  .badge.realm {
    background: var(--state-good);
  }
  .badge.connecting {
    background: var(--conn-connecting);
  }
  .badge.connected {
    background: var(--conn-connected);
  }
  .badge.logon {
    background: var(--conn-logon);
  }
  .badge.menu {
    background: var(--conn-menu);
  }
  .badge.lost {
    color: var(--text-on-danger);
    background: var(--state-danger-fill);
  }
  .link.connect {
    color: var(--state-good);
  }
  .link.more {
    margin-left: -6px;
    padding: 1px 4px;
  }
  .dim {
    color: var(--text-dim);
    font-size: var(--size-small);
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
  .narration.paused::before {
    color: var(--state-paused);
  }
  .narration.errand {
    color: var(--accent);
  }
  .narration.errand::before {
    color: var(--accent);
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
  ul.menu button.town {
    padding-left: 24px;
  }
  kbd {
    font: inherit;
    font-size: var(--size-small);
    color: var(--text-dim);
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
