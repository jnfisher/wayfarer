<script lang="ts">
  import { onMount } from "svelte";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import { WebglAddon } from "@xterm/addon-webgl";
  import "@xterm/xterm/css/xterm.css";
  import { RECOVER_TITLE, TOWNS, bossTitle, botButtons, combatTitle, fleeTitle, errandItems, linkButton, narrationLine, sysGotoTitle } from "./lib/bot";
  import { keyBytes, type GatewayClient } from "./lib/gateway";
  import { HEADER_CELL_PX, bar, barSize, expText, fitHeader, levelClass, roomText } from "./lib/header";
  import { badgeText, classBadge } from "./lib/classes";
  import { InputHistory } from "./lib/input";
  import { HELP_KEY } from "./lib/keys";
  import { TERM_COLS, TERM_ROWS, fitFontSize, fitZoomedFontSize } from "./lib/layout";
  import type { TerminalSinks } from "./lib/sinks";
  import { FONT_FAMILY, FONT_NAME, onThemeChange, terminalTheme } from "./lib/theme";
  import type { SpellPlan } from "./lib/spells";
  import { planRow, planTotals } from "./lib/spells";
  import { chipFor, chipMenu, followerErrands, followingName, leavesFirst, partySessions, type Names } from "./lib/parties";
  import type { CharacterState, PartyStatus, SessionInfo } from "./proto";

  interface Props {
    info: SessionInfo;
    /** 1-based, for Alt+n. */
    number: number;
    focused: boolean;
    /** Font size steps above (or below) "fit to tile". */
    zoom: number;
    /** Zoomed to fill the window (Alt+Z): the font is kept small enough for more rows of text. */
    full?: boolean;
    /** The gateway connection is down: say so over the terminal. */
    offline: string | null;
    client: GatewayClient;
    sinks: TerminalSinks;
    onfocus: () => void;
    /** Open or close the help overlay. */
    onhelp: () => void;
    /** What the brain knows of the character; null when no brain is attached. */
    character?: CharacterState | null;
    /** The brain's last spell plan for the character. */
    plan?: SpellPlan;
    /** Why the brain gave no plan, when it said. */
    planRefusal?: string;
    /** Minimized to the dock: kept running, but not shown. */
    hidden?: boolean;
    /** The `[▬]` button: minimize this tile. */
    onminimize?: () => void;
    /** The brain's parties, for the party chip. */
    parties?: PartyStatus[];
    /** Display names by session id. */
    names?: Names;
  }

  let {
    info,
    number,
    focused,
    zoom,
    full = false,
    offline,
    client,
    sinks,
    onfocus,
    onhelp,
    character = null,
    plan,
    planRefusal,
    hidden = false,
    onminimize,
    parties = [],
    names = {},
  }: Props = $props();

  let headerWidth = $state(0);
  const c = $derived(character);
  const classTag = $derived(classBadge(c?.class));
  const headerText = $derived({ number, name: info.name, server: info.server, state: info.state, character: c });
  const headerCols = $derived(Math.floor(headerWidth / HEADER_CELL_PX));
  /** The bars shrink before the header drops anything (`fitHeader`). */
  const bars = $derived(barSize(headerText, headerCols));
  const hp = $derived(bar(c?.hp, c?.hp_max, bars));
  const mana = $derived(bar(c?.mana, c?.mana_max, bars));
  const buttons = $derived(botButtons(c?.bot));
  const narration = $derived(narrationLine(c?.bot));
  const link = $derived(linkButton(info.state));
  const errand = $derived(c?.errand ?? undefined);
  const party = $derived(chipFor(parties, info.id, names));
  const partyMenu = $derived(chipMenu(parties, info.id, names));
  const following = $derived(followingName(parties, info.id, names));
  const errands = $derived(followerErrands(errandItems(c?.bot, errand, c?.places ?? []), following));
  /** The party chip's menu is open. */
  let partyOpen = $state(false);
  /** The errand menu is open. */
  let menuOpen = $state(false);
  /** The spell plan is showing. */
  let planOpen = $state(false);
  /** The connect button's menu is open (C-093). */
  let connectOpen = $state(false);
  /** The errand menu's sysop goto towns are showing (C-080). */
  let gotoOpen = $state(false);
  /** In a party: a sysop goto takes all of it. */
  const inParty = $derived(parties.some((p) => p.party.leader === info.id || p.party.followers.includes(info.id)));
  const shown = $derived(
    fitHeader(headerText, headerCols, party ? party.text.length + 3 : 0),
  );

  let host: HTMLDivElement;
  let input: HTMLInputElement;
  let term: Terminal | undefined;
  let fit: FitAddon | undefined;
  let keys = $state(false);
  let line = $state("");
  let ready = $state(false);
  const history = new InputHistory();
  /** A side of the frame: enough ║ for a tile 4,800 px tall. */
  const SIDE = "║\n".repeat(300);

  onMount(() => {
    let disposed = false;
    let observer: ResizeObserver | undefined;
    let detach: (() => void) | undefined;
    // The terminal's colours follow the theme at once (the sixteen are the theme's).
    const unTheme = onThemeChange(() => {
      if (term) term.options.theme = terminalTheme();
    });
    (async () => {
      // Measure with the VGA font, not the fallback.
      await document.fonts.load(`16px "${FONT_NAME}"`).catch(() => undefined);
      if (disposed) return;
      const t = new Terminal({
        cols: TERM_COLS,
        rows: TERM_ROWS,
        scrollback: 10_000,
        fontFamily: FONT_FAMILY,
        fontSize: 16,
        lineHeight: 1,
        fontWeight: "normal",
        fontWeightBold: "normal",
        drawBoldTextInBrightColors: true,
        theme: terminalTheme(),
        cursorBlink: false,
        disableStdin: true,
      });
      term = t;
      fit = new FitAddon();
      t.loadAddon(fit);
      t.open(host);
      try {
        const webgl = new WebglAddon();
        webgl.onContextLoss(() => webgl.dispose());
        t.loadAddon(webgl);
      } catch {
        // No WebGL: xterm's DOM renderer carries on.
      }
      t.onData((data) => {
        if (keys) client.sendKeys(info.id, keyBytes(data));
      });
      refit();
      observer = new ResizeObserver(() => refit());
      observer.observe(host);
      detach = sinks.attach(info.id, { write: (text) => t.write(text), reset: () => t.reset() });
      ready = true;
    })();
    return () => {
      disposed = true;
      unTheme();
      observer?.disconnect();
      detach?.();
      term?.dispose();
    };
  });

  /** Size the font so 80 columns fill the tile's width (plus the zoom), rows to fill its height.
   * Zoomed to the window, the font stops growing where fewer than `ZOOMED_ROWS` rows would show. */
  function refit() {
    if (!term || !fit || host.clientWidth === 0) return;
    const fitted = full ? fitZoomedFontSize(host.clientWidth, host.clientHeight) : fitFontSize(host.clientWidth);
    let size = Math.max(6, fitted + zoom);
    term.options.fontSize = size;
    if (zoom <= 0) {
      // xterm rounds cells to device pixels and keeps room for its scrollbar: step down until
      // all 80 columns really fit.
      while (size > 6 && (fit.proposeDimensions()?.cols ?? TERM_COLS) < TERM_COLS) {
        size -= 1;
        term.options.fontSize = size;
      }
    }
    const rows = Math.max(1, fit.proposeDimensions()?.rows ?? TERM_ROWS);
    if (term.rows !== rows || term.cols !== TERM_COLS) term.resize(TERM_COLS, rows);
  }

  $effect(() => {
    void zoom;
    void full;
    refit();
  });

  $effect(() => {
    if (focused && ready) focusInput();
  });

  function focusInput() {
    if (keys) term?.focus();
    else input?.focus();
  }

  function toggleKeys() {
    keys = !keys;
    if (term) term.options.disableStdin = !keys;
    onfocus();
    focusInput();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === HELP_KEY && line === "") {
      e.preventDefault();
      onhelp();
    } else if (e.key === "Enter") {
      e.preventDefault();
      client.sendLine(info.id, line);
      history.push(line);
      line = "";
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      line = history.up(line);
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      line = history.down();
    }
  }
</script>

<svelte:window
  onclick={() => (menuOpen = false)}
  onkeydown={(e) => {
    if (e.key === 'Escape') menuOpen = false;
  }}
/>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<section
  class="tile"
  data-session={info.id}
  class:focused
  class:hidden
  onclick={() => {
    onfocus();
    focusInput();
  }}
>
  <!-- Every span's width in cells is counted in lib/header.ts: change both together. Two
       rows: the frame's top with who and how they are, then where they are and the controls. -->
  <header bind:clientWidth={headerWidth}>
    <span class="frame">{"╔═ "}</span>
    <span class="num">{number}</span>
    {#if classTag}
      <span class="frame">{" "}</span><span
        class="classbadge"
        style:background={classTag.bg}
        style:color={classTag.fg}
        title={c?.class ?? ""}>{" " + badgeText(classTag) + " "}</span
      >
    {/if}
    <span class="name">{" " + info.name}</span>
    {#if c}
      {#if shown.has("level")}
        <span class="level">{"  " + levelClass(c)}</span>
      {/if}
      {#if shown.has("hp")}
        <span class="frame">{" ═ "}</span>
        <span class="label">{"HP "}</span>
        <span class="bar {hp.tone}"><span class="full">{hp.full}</span><span class="empty">{hp.empty}</span></span>
        <span class="nums">{" " + hp.text}</span>
      {/if}
      {#if shown.has("mana")}
        <span class="label">{"  MA "}</span>
        <span class="bar {mana.tone}"><span class="full">{mana.full}</span><span class="empty">{mana.empty}</span></span>
        <span class="nums">{" " + mana.text}</span>
      {/if}
      {#if shown.has("exp")}
        <span class="frame">{" ═ "}</span>
        <span class="exp">{expText(c)}</span>
      {/if}
    {/if}
    <span class="frame fill"></span>
    <span class="frame">{"═╗"}</span>
  </header>
  <div class="controls">
    {#if c}
      <span class="room" title={roomText(c)}>{roomText(c)}</span>
    {:else}
      <span class="room"></span>
    {/if}
    {#if party}
      <button
        class="ctl party {party.tone}"
        title={party.title}
        aria-label="Party: {party.text}"
        aria-expanded={partyOpen}
        onclick={(e) => {
          e.stopPropagation();
          partyOpen = !partyOpen;
        }}>{party.text}</button
      >
      <span class="sep">{" │ "}</span>
    {:else if partyMenu.length > 0 && c && info.state === "realm"}
      <button
        class="ctl party none"
        title="Join a party"
        aria-label="Join a party"
        aria-expanded={partyOpen}
        onclick={(e) => {
          e.stopPropagation();
          partyOpen = !partyOpen;
        }}>[party]</button
      >
      <span class="sep">{" │ "}</span>
    {/if}
    {#if buttons.length > 0}
      {#each buttons as b (b.action)}
        <button
          class="ctl {b.action}"
          title={b.title}
          aria-label="{b.action} the bot"
          onclick={(e) => {
            e.stopPropagation();
            client.botControl(info.id, b.action);
          }}>[{b.label}]</button
        >
      {/each}
      <span class="sep">{" │ "}</span>
    {/if}
    {#if shown.has("server")}
      <span class="server">{info.server}</span>
      <span class="sep">{" │ "}</span>
    {/if}
    <span class="badge {info.state}">{info.state}</span>
    {#if link}
      <button
        class="ctl link {link.action}"
        title={link.title}
        onclick={(e) => {
          e.stopPropagation();
          client.sessionControl(info.id, link.action);
        }}>[{link.label}]</button
      >{#if link.action === "connect"}<button
          class="ctl link more"
          aria-label="Connect options"
          aria-expanded={connectOpen}
          title="Other ways to connect: recover a character nearly killed"
          onclick={(e) => {
            e.stopPropagation();
            connectOpen = !connectOpen;
          }}>▾</button
        >{/if}
    {/if}
    {#if onminimize}
      <button
        class="ctl minimize"
        aria-label="Minimize {info.name}"
        title="Minimize to the bar at the bottom (click its name there to bring it back)"
        onclick={(e) => {
          e.stopPropagation();
          onminimize?.();
        }}>[▬]</button
      >
    {/if}
    {#if c?.bot && info.state === "realm"}
      {@const boss = c.bot.boss_mode ?? false}
      <button
        class="ctl boss"
        class:on={boss}
        aria-label="Boss fight mode"
        aria-pressed={boss}
        title={bossTitle(boss, inParty)}
        onclick={(e) => {
          e.stopPropagation();
          // The whole party goes into a boss fight together; Shift+click is this one only.
          for (const id of e.shiftKey ? [info.id] : partySessions(parties, info.id)) client.setBossMode(id, !boss);
        }}>{boss ? "[☠]" : "[-]"}</button
      >
      {@const flee = (c.bot.flee_on ?? false) && !boss}
      <button
        class="ctl flee"
        class:on={flee}
        aria-label="Fleeing"
        aria-pressed={flee}
        disabled={boss}
        title={fleeTitle(flee, boss)}
        onclick={(e) => {
          e.stopPropagation();
          client.setFlee(info.id, !flee);
        }}>[»]</button
      >
      {@const combat = !(c.bot.combat_off ?? false)}
      <button
        class="ctl combat"
        class:on={combat}
        aria-label="Combat"
        aria-pressed={combat}
        title={combatTitle(combat, !combat && (c.bot.journey?.passive ?? false))}
        onclick={(e) => {
          e.stopPropagation();
          client.setCombat(info.id, !combat);
        }}>[⚔]</button
      >
    {/if}
    {#if c && info.state === "realm"}
      <span class="menu">
        <button
          class="ctl"
          aria-label="Errands"
          aria-expanded={menuOpen}
          title="Errands: pick up all, equip all"
          onclick={(e) => {
            e.stopPropagation();
            menuOpen = !menuOpen;
          }}>[▼]</button
        >
      </span>
    {/if}
    {#if !c}
      <span class="nobrain">{" no brain"}</span>
    {/if}
  </div>
    {#if partyOpen && partyMenu.length > 0}
      <ul class="errands party-menu" role="menu" aria-label="Party">
        {#each partyMenu as item (item.label)}
          <li role="none">
            <button
              role="menuitem"
              onclick={(e) => {
                e.stopPropagation();
                partyOpen = false;
                if (item.kind === "leave") client.leaveParty(info.id);
                else client.joinParty(info.id, item.party);
              }}>{item.label}</button
            >
          </li>
        {/each}
      </ul>
    {/if}
    {#if connectOpen && link?.action === "connect"}
      <ul class="errands" role="menu" aria-label="Connect options">
        <li role="none">
          <button
            role="menuitem"
            title={RECOVER_TITLE}
            onclick={(e) => {
              e.stopPropagation();
              connectOpen = false;
              client.recoverTo(info.id, "silvermere");
            }}>Connect and recover in Silvermere</button
          >
        </li>
      </ul>
    {/if}
    {#if menuOpen}
      <ul class="errands" role="menu" aria-label="Errands">
        {#each errands as item (item.action)}
          <li role="none">
            <button
              role="menuitem"
              disabled={item.disabled}
              title={item.title}
              onclick={(e) => {
                e.stopPropagation();
                menuOpen = false;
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
                  menuOpen = false;
                  gotoOpen = false;
                  client.sysGoto(info.id, t.town);
                }}>{t.label}</button
              >
            </li>
          {/each}
        {/if}
      </ul>
    {/if}
  {#if planOpen}
    <div class="plan" role="region" aria-label="Spell plan">
      <div class="head">
        <span>Spell plan</span>
        <button class="ctl" aria-label="Close the spell plan" onclick={() => (planOpen = false)}>[x]</button>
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
          class="buy-btn"
          disabled={errands[0]?.disabled !== false || !plan.items.some((i) => i.usable)}
          title="{following ? `${leavesFirst(following)}. ` : ''}Withdraw from the Bank of Godfrey if the cash falls short, walk to the shops, buy what the money covers (the cheapest first) and read the scrolls"
          onclick={() => client.botControl(info.id, "buy_spells")}>buy spells</button
        >
      {/if}
    </div>
  {/if}
  {#if errand}
    <div class="narration errand" title="An errand: cancel it from the [▼] menu">{errand}</div>
  {:else if narration !== null}
    <div class="narration {c?.bot?.state}" title={c?.bot?.reason ?? ""}>{narration}</div>
  {/if}
  <div class="screen">
    <div class="term" class:full bind:this={host}></div>
    {#if offline}
      <div class="offline">{offline}</div>
    {/if}
  </div>
  <footer>
    <span class="prompt">{keys ? "keys" : ">"}</span>
    <input
      bind:this={input}
      bind:value={line}
      {onkeydown}
      disabled={keys}
      spellcheck="false"
      autocomplete="off"
      aria-label="Input for {info.name}"
    />
    <button
      class:on={keys}
      title="Send keystrokes typed in the terminal straight to the game"
      onclick={(e) => {
        e.stopPropagation();
        toggleKeys();
      }}>keys</button
    >
    <button
      title="Show wayfarer's keys and controls"
      aria-label="Help"
      onclick={(e) => {
        e.stopPropagation();
        onhelp();
      }}>?</button
    >
  </footer>
  <div class="bottom" aria-hidden="true">
    <span>╚</span><span class="fill"></span><span>╝</span>
  </div>
  <div class="side left" aria-hidden="true">{SIDE}</div>
  <div class="side right" aria-hidden="true">{SIDE}</div>
</section>

<style>
  /* The frame is drawn with the VGA font's own double-line glyphs, at the fixed 16 px of the
     header: ╔ ═ ╗ in the header, a column of ║ down each side, ╚ ═ ╝ at the bottom. So the
     strokes meet at every tile size and browser zoom (in the 8x16 cell ║ is two 2 px strokes
     at x 2-3 and 5-6, and ═ two 1 px strokes at rows 5 and 7; docs/web-ui.md). */
  .tile {
    /* The frame alone takes the focus colour; menus and the plan keep --line. */
    --frame: var(--line);
    --cell: 8px;
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 0 var(--cell);
    background: var(--term-background);
    /* The header, frame and input are laid out in the VGA font's 8x16 cells in every theme. */
    font-family: var(--font-terminal);
    font-size: 16px;
  }
  /* 1 px into the header and the bottom row, where ╔ ╗ ╚ ╝ have the same two strokes, so no
     seam shows where they meet. */
  .side {
    position: absolute;
    top: 15px;
    bottom: calc(var(--cell) - 1px);
    width: var(--cell);
    overflow: hidden;
    white-space: pre;
    line-height: 16px;
    color: var(--frame);
    /* The same strokes under the glyphs, for the seams between them at fractional zooms. */
    background: linear-gradient(
      to right,
      transparent 2px,
      var(--frame) 2px 4px,
      transparent 4px 5px,
      var(--frame) 5px 7px,
      transparent 7px
    );
    pointer-events: none;
  }
  .side.left {
    left: 0;
  }
  .side.right {
    right: 0;
  }
  .tile.focused {
    --frame: var(--line-focus);
  }
  header,
  .bottom {
    display: flex;
    margin: 0 calc(-1 * var(--cell));
    white-space: pre;
    overflow: hidden;
    color: var(--frame);
    line-height: 16px;
  }
  header {
    height: 16px;
  }
  /* ╚ and ╝ have all their strokes in the cell's top half. */
  .bottom {
    height: var(--cell);
  }
  .fill {
    flex: 1;
    min-width: 1ch;
    overflow: hidden;
  }
  header .fill {
    margin: 0 1ch;
  }
  /* The header's second row, inside the frame: the room on the left, cut to fit, and the
     controls on the right. */
  .controls {
    display: flex;
    height: 16px;
    line-height: 16px;
    padding: 0 1ch 0 0;
    white-space: pre;
    overflow: hidden;
  }
  .controls .room {
    flex: 1;
    min-width: 8ch;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .controls .sep {
    color: var(--frame);
  }
  .fill::before {
    content: "══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════";
  }
  .num {
    color: var(--text-dim);
  }
  /* The class badge (C-106): its colours come from lib/classes.ts. */
  .classbadge {
    flex: none;
  }
  .name {
    color: var(--emphasis);
  }
  .level,
  .label {
    color: var(--text);
  }
  .nums,
  .room {
    color: var(--text-strong);
  }
  .exp {
    color: var(--state-exp);
  }
  .bar .empty {
    color: var(--text-dim);
  }
  .bar.good .full {
    color: var(--state-good);
  }
  .bar.warn .full {
    color: var(--state-warning);
  }
  .bar.bad .full {
    color: var(--state-danger);
  }
  .nobrain {
    color: var(--text-dim);
  }
  .server {
    color: var(--info);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .badge {
    padding: 0 1ch;
    color: var(--text-on-raised);
    background: var(--surface-raised);
  }
  .badge.connecting {
    background: var(--conn-connecting);
    color: var(--text-on-fill);
  }
  .badge.connected {
    background: var(--conn-connected);
    color: var(--text-on-fill);
  }
  .badge.logon {
    background: var(--conn-logon);
    color: var(--text-on-fill);
  }
  .badge.menu {
    background: var(--conn-menu);
    color: var(--text-on-fill);
  }
  .badge.realm {
    background: var(--state-good);
    color: var(--text-on-fill);
  }
  .badge.lost {
    background: var(--state-danger);
    color: var(--text-on-fill);
  }
  .badge.closed {
    background: var(--state-off);
    color: var(--text);
  }
  /* The bot's buttons sit in the header's 16 px line: one cell each for the brackets and the
     glyph (lib/bot.ts BUTTON_CELLS). */
  .controls .ctl {
    padding: 0;
    border: none;
    line-height: 16px;
    color: var(--text);
  }
  .controls .ctl:hover {
    color: var(--text-strong);
  }
  .controls .ctl.start,
  .controls .ctl.resume {
    color: var(--state-running);
  }
  .tile.hidden {
    display: none;
  }
  .controls .ctl.boss {
    margin-left: 1ch;
    color: var(--text-dim);
  }
  .controls .ctl.boss.on {
    color: var(--text-on-fill);
    background: var(--state-danger);
  }
  .controls .ctl.flee {
    color: var(--text-dim);
  }
  .controls .ctl.flee.on {
    color: var(--text-on-fill);
    background: var(--state-good);
  }
  .controls .ctl.combat {
    color: var(--text-dim);
  }
  .controls .ctl.combat.on {
    color: var(--text-on-fill);
    background: var(--state-good);
  }
  .controls .ctl.minimize {
    margin-left: 1ch;
  }
  /* The party chip: long follower lists are cut, the whole list is its title. */
  .controls .ctl.party {
    max-width: 32ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .controls .ctl.party.leader {
    color: var(--emphasis);
  }
  .controls .ctl.party.follower {
    color: var(--state-party);
  }
  .controls .ctl.party.warn {
    color: var(--text-on-fill);
    background: var(--emphasis);
  }
  .controls .ctl.party.none {
    color: var(--text-dim);
  }
  ul.party-menu {
    right: auto;
    left: 50%;
  }
  .controls .menu {
    position: relative;
    margin-left: 1ch;
  }
  /* Outside the header, which clips what overflows it. */
  ul.errands {
    position: absolute;
    right: var(--cell);
    top: 32px;
    z-index: 5;
    margin: 0;
    padding: 2px 0;
    list-style: none;
    background: var(--surface-inset);
    border: 1px solid var(--line);
    white-space: nowrap;
  }
  ul.errands button {
    display: block;
    width: 100%;
    text-align: left;
    padding: 0 1ch;
    color: var(--text);
  }
  ul.errands button:hover:not(:disabled) {
    color: var(--text-on-fill);
    background: var(--accent);
  }
  ul.errands button.town {
    padding-left: 3ch;
  }
  ul.errands button:disabled {
    color: var(--text-dim);
  }
  .plan {
    max-height: 40%;
    overflow-y: auto;
    padding: 2px 1ch;
    background: var(--surface-inset);
    border-bottom: 1px solid var(--line);
    font-size: 0.9em;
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
    color: var(--text);
  }
  .plan li.later {
    color: var(--text-dim);
  }
  .plan li.affordable {
    color: var(--state-good);
  }
  .plan .buy-btn {
    margin-top: 2px;
    background: var(--state-good);
    color: var(--text-on-fill);
  }
  .plan .buy-btn:disabled {
    background: var(--state-off);
  }
  .plan .totals {
    margin: 2px 0 0;
    color: var(--emphasis);
  }
  .narration.errand {
    color: var(--accent);
  }
  .controls .ctl.link {
    margin-left: 1ch;
  }
  .controls .ctl.connect {
    color: var(--state-good);
  }
  .controls .ctl.stop {
    color: var(--state-danger);
  }
  /* What the bot is doing, under the header while it runs or is paused. */
  .narration {
    height: 16px;
    line-height: 16px;
    padding: 0 1ch;
    overflow: hidden;
    white-space: pre;
    text-overflow: ellipsis;
    color: var(--accent);
  }
  .narration.paused {
    color: var(--state-paused);
  }
  .screen {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .term {
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    /* xterm's own layers (its scrollbar at z-index 11) stack inside the terminal, under the
       full-screen views (the gear planner, the combat zoom) and the help. */
    isolation: isolate;
  }
  /* Zoomed to the window, the 80 columns are narrower than it: in the middle, not at the left. */
  .term.full :global(.xterm-screen) {
    margin: 0 auto;
  }
  .offline {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    padding: 0 1ch;
    text-align: center;
    color: var(--text-on-danger);
    background: var(--state-danger-fill);
  }
  footer {
    display: flex;
    align-items: stretch;
    border-top: 1px solid var(--frame);
    line-height: 16px;
  }
  .prompt {
    padding: 2px 1ch;
    color: var(--state-good);
  }
  input {
    flex: 1;
    min-width: 0;
    font: inherit;
    color: var(--text-strong);
    background: transparent;
    border: none;
    outline: none;
    caret-color: var(--state-good);
  }
  input:disabled {
    color: var(--text-dim);
  }
  button {
    font: inherit;
    color: var(--text-dim);
    background: transparent;
    border: none;
    border-left: 1px solid var(--frame);
    padding: 0 1ch;
    cursor: pointer;
  }
  button.on {
    color: var(--text-on-fill);
    background: var(--emphasis);
  }
</style>
