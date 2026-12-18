<script lang="ts">
  // The pane's controls (C-168, docs/web-ui.md "The pane's controls"): Off, Stay, the route or
  // Boss, exactly one lit, and the Combat and Flee when low switches; out of the realm the
  // connection's badge and Connect (with "recover in Silvermere" under its ▾). A pane's header
  // draws them on its second row; the Command view's focused card under its narration (C-170).
  import type { PaneControls, PaneSend } from "../lib/bot";

  let {
    row,
    onsend,
    open = $bindable(false),
    onopen,
  }: {
    row: PaneControls;
    onsend: (sends: PaneSend[]) => void;
    /** Whether the Connect ▾ menu is open; a header binds it to keep one menu open at a time. */
    open?: boolean;
    /** The Connect ▾ menu opened: the header closes its own. */
    onopen?: () => void;
  } = $props();
</script>

<svelte:window
  onclick={() => (open = false)}
  onkeydown={(e) => {
    if (e.key === "Escape") open = false;
  }}
/>

{#if row.kind === "bot"}
  <div class="seg" role="group" aria-label="What the bot is doing">
    {#each row.segments as g (g.state)}
      <span class="segment {g.state}" class:lit={g.lit} class:kept={g.kept}>
        <button
          aria-pressed={g.lit}
          aria-label={g.state === "route" ? "Route" : g.label}
          title={g.title}
          onclick={(e) => {
            e.stopPropagation();
            onsend(e.shiftKey ? g.shiftSends : g.sends);
          }}>{g.state === "boss" ? "☠ " : ""}{g.label}</button
        >{#if g.drop}<button
            class="drop"
            aria-label="Drop the route"
            title={g.drop.title}
            onclick={(e) => {
              e.stopPropagation();
              onsend(g.drop?.sends ?? []);
            }}>✕</button
          >{/if}
      </span>
    {/each}
  </div>
  <span class="spacer"></span>
  <button
    class="switch"
    class:on={row.combat.on}
    aria-label="Combat"
    aria-pressed={row.combat.on}
    title={row.combat.title}
    onclick={(e) => {
      e.stopPropagation();
      onsend(row.kind === "bot" ? row.combat.sends : []);
    }}><span class="knob"></span>Combat</button
  >
  <button
    class="switch"
    class:on={row.flee.on}
    class:locked={row.flee.locked}
    aria-label="Flee when low"
    aria-pressed={row.flee.on}
    disabled={row.flee.locked}
    title={row.flee.title}
    onclick={(e) => {
      e.stopPropagation();
      onsend(row.kind === "bot" ? row.flee.sends : []);
    }}><span class="knob"></span><span class="word">Flee when low</span></button
  >
{:else if row.kind === "connection"}
  <span class="badge {row.badge}" title={row.badge}>{row.badge}</span>
  {#if row.link}
    <span class="linkpair"
      ><button
        class="btn link {row.link.action}"
        title={row.link.title}
        onclick={(e) => {
          e.stopPropagation();
          onsend(row.kind === "connection" ? (row.link?.sends ?? []) : []);
        }}>{row.link.action === "connect" ? "Connect" : "Log off"}</button
      >{#if row.recover}<button
          class="btn link more"
          aria-label="Connect options"
          aria-expanded={open}
          title="Other ways to connect: recover a character nearly killed"
          onclick={(e) => {
            e.stopPropagation();
            open = !open;
            if (open) onopen?.();
          }}>▾</button
        >{/if}</span
    >
  {/if}
  <span class="spacer"></span>
  {#if open && row.recover}
    <ul class="menu" role="menu" aria-label="Connect options">
      <li role="none">
        <button
          role="menuitem"
          title={row.recover.title}
          onclick={(e) => {
            e.stopPropagation();
            open = false;
            onsend(row.kind === "connection" ? (row.recover?.sends ?? []) : []);
          }}>{row.recover.label}</button
        >
      </li>
    </ul>
  {/if}
{:else}
  <span class="dim">{row.text}</span>
  <span class="spacer"></span>
{/if}

<style>
  .spacer {
    flex: 1;
    min-width: 0;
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
  /* The one control: four segments in a frame, exactly one lit. */
  .seg {
    display: inline-flex;
    /* Shrinks to its box (a Command card is narrow): only the route's name gives way. */
    flex: 0 1 auto;
    min-width: 0;
    max-width: 100%;
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    overflow: hidden;
  }
  .segment {
    display: inline-flex;
    flex: none;
    align-items: center;
  }
  .segment.route {
    flex: 0 1 auto;
    min-width: 0;
  }
  .segment + .segment {
    border-left: var(--border-panel) var(--line);
  }
  .segment button {
    border: none;
    color: var(--text-dim);
    max-width: 26ch;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* In a narrow box (a Command card) the route takes a row of its own under Off, Stay and
     Boss, and a long loop name wraps there rather than leaving the card. */
  @container controls (max-width: 360px) {
    .seg {
      flex-wrap: wrap;
      width: 100%;
    }
    .segment.route {
      order: 1;
      flex: 1 1 100%;
      justify-content: space-between;
      border-left: none;
      border-top: var(--border-panel) var(--line);
    }
    .segment.boss {
      flex: 1 1 auto;
    }
    .segment.route button:not(.drop) {
      max-width: none;
      text-align: left;
      overflow-wrap: anywhere;
    }
    .segment.route button.drop {
      flex: none;
      overflow: visible;
      padding: 1px 8px;
    }
  }
  .segment button.drop {
    padding: 1px 6px 1px 0;
  }
  .segment.lit {
    background: var(--surface-hover);
  }
  .segment.lit button {
    color: var(--text-strong);
  }
  .segment.stay.lit button {
    color: var(--state-running);
  }
  .segment.route.lit button,
  .segment.route.kept button {
    color: var(--accent);
  }
  .segment.boss.lit {
    background: var(--state-danger);
  }
  .segment.boss.lit button {
    color: var(--text-on-fill);
  }
  .segment.boss.kept button {
    color: var(--state-danger);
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
  .switch.locked .word {
    text-decoration: line-through;
  }
  .linkpair {
    display: inline-flex;
    flex: none;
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
</style>
