<script lang="ts">
  // One pane of the Play view (C-167): the character's terminal, exactly as a tile's, under its
  // header. A click focuses it; the focused pane has the accent border, and in keys mode the
  // border says so. Its body is the terminal or Reader (C-169), which lies over the terminal;
  // keys mode and a full-screen display give the terminal back until the pane scrolls again.
  import Terminal from "../Terminal.svelte";
  import PaneHeader from "./PaneHeader.svelte";
  import Reader from "./Reader.svelte";
  import { eventsVersion, pauseText, readerPause, type PaneView } from "../lib/reader";
  import type { DevLog } from "../lib/state";
  import type { GatewayClient } from "../lib/gateway";
  import type { Names } from "../lib/parties";
  import type { TerminalSinks } from "../lib/sinks";
  import type { SpellPlan } from "../lib/spells";
  import type { CharacterState, PartyStatus, SessionInfo } from "../proto";

  let {
    info,
    number,
    focused,
    zoom,
    full,
    offline,
    client,
    sinks,
    character,
    parties,
    names,
    plan,
    planRefusal,
    keys,
    alone,
    view,
    onview,
    log,
    tick,
    onfocus,
    oninput,
    onkeys,
    onkey,
    onmap,
    onalone,
    onhide,
    onhelp,
    onroute,
    onsettings = () => {},
  }: {
    info: SessionInfo;
    number: number;
    focused: boolean;
    zoom: number;
    full: boolean;
    offline: string | null;
    client: GatewayClient;
    sinks: TerminalSinks;
    character: CharacterState | null;
    parties: PartyStatus[];
    names: Names;
    plan?: SpellPlan;
    planRefusal?: string;
    keys: boolean;
    alone: boolean;
    view: PaneView;
    onview: (view: PaneView) => void;
    /** The events the page holds, for Reader; not reactive: `tick` says when they changed. */
    log: DevLog;
    tick: number;
    onfocus: () => void;
    /** Out of keys mode, a click gives the keyboard back to the input line. */
    oninput: () => void;
    onkeys: () => void;
    /** A key typed in the terminal in keys mode. */
    onkey: (data: string) => void;
    onmap: () => void;
    onalone: () => void;
    onhide: () => void;
    onhelp: () => void;
    onroute: () => void;
    /** Settings… in the pane's menu. */
    onsettings?: () => void;
  } = $props();

  // `tick` is bumped when any character's events change; `version` only when this one's did,
  // so the other panes' Readers are left alone.
  const version = $derived.by(() => {
    void tick;
    return eventsVersion(log.events[info.id]);
  });
  const events = $derived.by(() => {
    void version;
    return log.events[info.id] ?? [];
  });
  const pause = $derived.by(() => {
    void version;
    return readerPause(events, keys);
  });
  const reading = $derived(view === "reader" && pause === null);

  let terminal: Terminal | undefined = $state();
  let ready = $state(false);

  // In keys mode the keyboard is the terminal's.
  $effect(() => {
    if (keys && ready) terminal?.focus();
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<section
  class="pane"
  class:focused
  class:keys
  data-session={info.id}
  onclick={() => {
    onfocus();
    if (keys) terminal?.focus();
    else oninput();
  }}
>
  <PaneHeader
    {info}
    {number}
    {character}
    {client}
    {parties}
    {names}
    {plan}
    {planRefusal}
    {keys}
    {alone}
    {view}
    paused={view === "reader" && pause ? pauseText(pause) : null}
    {onview}
    {onkeys}
    {onmap}
    {onalone}
    {onhide}
    {onhelp}
    {onroute}
    {onsettings}
  />
  <div class="screen">
    <Terminal
      bind:this={terminal}
      session={info.id}
      {sinks}
      {zoom}
      {full}
      {keys}
      {onkey}
      onready={() => (ready = true)}
    />
    {#if reading}
      <Reader {events} {version} {character} />
    {:else if view === "reader" && pause}
      <div class="paused" role="status">{pauseText(pause)}</div>
    {/if}
    {#if offline}
      <div class="offline">{offline}</div>
    {/if}
  </div>
  {#if keys}
    <span class="keys-tag" aria-hidden="true">KEYS</span>
  {/if}
</section>

<style>
  .pane {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    background: var(--term-background);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
  }
  .pane.focused {
    border-color: var(--line-focus);
    box-shadow: 0 0 0 1px var(--line-focus);
  }
  .pane.keys {
    border-color: var(--emphasis);
    box-shadow: 0 0 0 1px var(--emphasis);
  }
  .screen {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    padding: 2px 4px;
  }
  .offline {
    position: absolute;
    z-index: 7;
    top: 0;
    left: 0;
    right: 0;
    padding: 0 1ch;
    text-align: center;
    font-family: var(--font-ui);
    color: var(--text-on-danger);
    background: var(--state-danger-fill);
  }
  .paused {
    position: absolute;
    top: 0;
    right: 0;
    z-index: 6;
    padding: 1px 8px;
    font-family: var(--font-ui);
    font-size: var(--size-small);
    color: var(--text-dim);
    background: var(--surface-overlay);
    border-bottom-left-radius: var(--radius-small);
  }
  .keys-tag {
    position: absolute;
    right: 10px;
    bottom: 4px;
    z-index: 12;
    padding: 0 6px;
    font-family: var(--font-ui);
    font-size: var(--size-small);
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--text-on-fill);
    background: var(--emphasis);
    border-radius: var(--radius-small);
  }
</style>
