<script lang="ts">
  // The Play view (C-167, docs/web-ui.md "Play"): one to six panes, the roster's ticks in the
  // roster's order, and one input line under them. App.svelte keeps who is on screen, the
  // focus, the font zooms and keys mode (its keys reach them); this lays them out and sends.
  import Pane from "./Pane.svelte";
  import InputLine from "./InputLine.svelte";
  import { EscEsc, Histories, keyLabel, Outbox } from "../lib/input";
  import { keyBytes, type GatewayClient } from "../lib/gateway";
  import type { Names } from "../lib/parties";
  import { paneGrid, readLine, targetsOf, type Reach } from "../lib/panes";
  import type { TerminalSinks } from "../lib/sinks";
  import type { SpellPlan } from "../lib/spells";
  import type { PaneView } from "../lib/reader";
  import type { DevLog } from "../lib/state";
  import type { CharacterState, PartyStatus, SessionInfo } from "../proto";

  let {
    sessions,
    shown,
    order,
    focusedId,
    characters,
    parties,
    names,
    plans,
    planRefusals,
    offline,
    client,
    sinks,
    zooms,
    fullZooms,
    alone,
    keysId,
    histories,
    views,
    onview,
    log,
    tick,
    onfocus,
    onhide,
    onalone,
    onmap,
    onroute,
    onhelp,
    onsettings = () => {},
    onkeys,
  }: {
    sessions: SessionInfo[];
    /** Who is on screen, in the roster's order. */
    shown: string[];
    /** Everyone in the roster's order. */
    order: string[];
    focusedId: string | undefined;
    /** The brain's snapshots; null with no brain attached. */
    characters: Record<string, CharacterState> | null;
    parties: PartyStatus[];
    names: Names;
    plans: Record<string, SpellPlan>;
    planRefusals: Record<string, string>;
    offline: string | null;
    client: GatewayClient;
    sinks: TerminalSinks;
    zooms: Record<string, number>;
    fullZooms: Record<string, number>;
    /** The focused pane alone (Alt+Z). */
    alone: boolean;
    /** The pane in keys mode, if any. */
    keysId: string | null;
    histories: Histories;
    /** Each character's body, Terminal or Reader (C-169); Terminal when not kept. */
    views: Record<string, PaneView>;
    onview: (id: string, view: PaneView) => void;
    /** The events the page holds (the dev panel's buffers), for Reader; not reactive. */
    log: DevLog;
    /** Bumped when `log` changed. */
    tick: number;
    onfocus: (id: string) => void;
    onhide: (id: string) => void;
    onalone: () => void;
    onmap: (id: string) => void;
    /** Route… on a pane with no route: the map on its loops and Go to box. */
    onroute: (id: string) => void;
    onhelp: () => void;
    /** Settings… in a pane's menu: the settings view on that character. */
    onsettings?: (id: string) => void;
    /** Keys mode on for a pane, or off (null). */
    onkeys: (id: string | null) => void;
  } = $props();

  const byId = $derived(new Map(sessions.map((s) => [s.id, s])));
  const onScreen = $derived(alone && focusedId && shown.includes(focusedId) ? [focusedId] : shown);
  const grid = $derived(paneGrid(onScreen.length));

  let reach = $state<Reach>("focused");
  let line = $state("");
  let inputLine: InputLine | undefined = $state();

  const targetContext = $derived({
    shown,
    focused: focusedId,
    order,
    parties,
    inRealm: sessions.filter((s) => s.state === "realm").map((s) => s.id),
  });
  const read = $derived(readLine(line, shown.length, sessions));
  const targets = $derived(
    targetsOf(read.address, reach, targetContext).map((id) => ({ id, name: byId.get(id)?.name ?? id })),
  );
  const hint = $derived(
    targets.length === 0
      ? "Nobody to send to: the line stays until you choose who"
      : `A move you type ends ${targets.map((t) => t.name).join(", ")}'s loop or Go to; other lines go beside the bot`,
  );

  // Every character's lines and keys, in the order they were typed.
  const outbox = new Outbox();

  /** A line: read its prefix, then one line to each it reaches, a moment apart in order, kept
   * (without its prefix) in the history of each it went to. False when it reaches nobody, so the
   * input line keeps it. */
  function send(typed: string, keypad = false): boolean {
    const r = readLine(typed, shown.length, sessions);
    const ids = targetsOf(r.address, reach, targetContext);
    if (ids.length === 0) return false;
    outbox.lines(ids, r.text, (id, text) => client.sendLine(id, text));
    if (!keypad) for (const id of ids) histories.of(id).push(r.text);
    return true;
  }

  // Keys mode: what was sent, and Esc twice to leave.
  let sent = $state<string[]>([]);
  const escEsc = new EscEsc();
  $effect(() => {
    void keysId;
    sent = [];
  });
  function onkey(id: string, data: string) {
    if (id !== keysId) return;
    if (escEsc.press(data, performance.now())) {
      onkeys(null);
      return;
    }
    const bytes = keyBytes(data);
    outbox.key(id, () => client.sendKeys(id, bytes));
    sent = [...sent, keyLabel(data)].slice(-24);
  }

  // The keyboard goes to the input line whenever the focus moves, out of keys mode.
  $effect(() => {
    void focusedId;
    if (keysId === null) inputLine?.focus();
  });
</script>

<div class="play">
  <div
    class="panes"
    style:grid-template-columns="repeat({grid.cols}, minmax(0, 1fr))"
    style:grid-template-rows="repeat({grid.rows}, minmax(0, 1fr))"
  >
    {#each onScreen as id (id)}
      {@const info = byId.get(id)}
      {#if info}
        {@const full = alone && id === focusedId}
        <Pane
          {info}
          number={shown.indexOf(id) + 1}
          focused={id === focusedId}
          zoom={full ? (fullZooms[id] ?? 0) : (zooms[id] ?? 0)}
          {full}
          {offline}
          {client}
          {sinks}
          character={characters ? (characters[id] ?? {}) : null}
          {parties}
          {names}
          plan={plans[id]}
          planRefusal={planRefusals[id]}
          keys={keysId === id}
          {alone}
          view={views[id] ?? "terminal"}
          onview={(v) => onview(id, v)}
          {log}
          {tick}
          onfocus={() => onfocus(id)}
          oninput={() => inputLine?.focus()}
          onkeys={() => onkeys(keysId === id ? null : id)}
          onkey={(data) => onkey(id, data)}
          onmap={() => onmap(id)}
          onroute={() => onroute(id)}
          {onalone}
          onhide={() => onhide(id)}
          {onhelp}
          onsettings={() => onsettings(id)}
        />
      {/if}
    {:else}
      <p class="empty">{offline ?? "No characters yet: add them in Accounts (Alt+A)."}</p>
    {/each}
  </div>
  <InputLine
    bind:this={inputLine}
    bind:line
    {focusedId}
    {histories}
    {reach}
    {targets}
    prefixed={read.address !== null}
    {hint}
    keysName={keysId ? (byId.get(keysId)?.name ?? keysId) : null}
    {sent}
    onreach={(r) => (reach = r)}
    onsend={send}
    {onhelp}
    onleavekeys={() => onkeys(null)}
  />
</div>

<style>
  .play {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--surface-page);
  }
  .panes {
    flex: 1;
    min-height: 0;
    display: grid;
    gap: 8px;
    padding: 8px;
  }
  .empty {
    margin: 2em;
    font-family: var(--font-ui);
    color: var(--text-dim);
  }
</style>
