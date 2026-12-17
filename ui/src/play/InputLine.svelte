<script lang="ts">
  // The Play view's one input line (C-167, docs/web-ui.md "Play"): it sends to the focused
  // character with every rule today's tile line has (history per character, `?` on an empty
  // line), "Typing to" widens it, and a prefix addresses one line. In keys mode it shows where
  // the keys go and what was sent.
  import { keypadMove, type Histories } from "../lib/input";
  import { HELP_KEY } from "../lib/keys";
  import { REACHES, type Reach } from "../lib/panes";

  let {
    line = $bindable(""),
    focusedId,
    histories,
    reach,
    reachLabels = {},
    targets,
    prefixed,
    hint,
    keysName,
    sent,
    onreach,
    onsend,
    onhelp,
    onleavekeys,
  }: {
    line?: string;
    /** Whose history Up and Down go through. */
    focusedId: string | undefined;
    histories: Histories;
    reach: Reach;
    /** The reach buttons' words where the view has its own ("focused card" on Command). */
    reachLabels?: Partial<Record<Reach, string>>;
    /** Who the line as typed goes to, in order. */
    targets: { id: string; name: string }[];
    /** The line has a prefix: the targets are its, not the reach's. */
    prefixed: boolean;
    /** What a typed line does to the bot, for those it goes to. */
    hint: string;
    /** In keys mode, whose game the keys go to; null otherwise. */
    keysName: string | null;
    /** The keys sent in this keys mode, oldest first. */
    sent: string[];
    onreach: (reach: Reach) => void;
    /** Enter: the line as typed (its prefix read by the view), or a keypad move. The view keeps
     * it in the history of each it went to; false when it went to nobody. */
    onsend: (line: string, keypad?: boolean) => boolean;
    onhelp: () => void;
    onleavekeys: () => void;
  } = $props();

  let input: HTMLInputElement | undefined = $state();

  /** Take the keyboard, unless a panel covers the view (it is `inert` under one, C-175). */
  export function focus() {
    if (input && !input.closest("[inert]")) input.focus();
  }

  function onkeydown(e: KeyboardEvent) {
    const history = focusedId ? histories.of(focusedId) : undefined;
    if (e.key === HELP_KEY && line === "") {
      e.preventDefault();
      onhelp();
      return;
    }
    const move = line === "" && !e.ctrlKey && !e.altKey && !e.metaKey ? keypadMove(e) : null;
    if (move) {
      e.preventDefault();
      onsend(move, true);
      return;
    }
    if (e.key === "Enter") {
      e.preventDefault();
      if (onsend(line)) {
        history?.reset();
        line = "";
      }
    } else if (e.key === "ArrowUp" && history) {
      e.preventDefault();
      line = history.up(line);
    } else if (e.key === "ArrowDown" && history) {
      e.preventDefault();
      line = history.down();
    }
  }
</script>

<div class="inputline" class:keys={keysName !== null}>
  {#if keysName !== null}
    <div class="row top">
      <span class="tag">KEYS</span>
      <span>keys go to <b>{keysName}</b>: Esc Esc or Keys to leave</span>
      <span class="spacer"></span>
      <button onclick={onleavekeys} title="Back to the input line (Ctrl+K)">Back to lines · Ctrl+K</button>
    </div>
    <div class="box sent" aria-label="Keys sent" aria-live="polite">
      <span class="dim">sent</span>
      {#each sent as k, i (i)}
        <kbd>{k}</kbd>
      {/each}
    </div>
  {:else}
    <div class="row top">
      <span class="dim">Typing to</span>
      {#each targets as t (t.id)}
        <span class="who">{t.name}</span>
      {:else}
        <span class="dim">nobody</span>
      {/each}
      <span class="reach" role="group" aria-label="Typing to">
        {#each REACHES as r (r.reach)}
          <button class:on={reach === r.reach && !prefixed} aria-pressed={reach === r.reach} onclick={() => onreach(r.reach)}
            >{reachLabels[r.reach] ?? r.label}</button
          >
        {/each}
      </span>
      <span class="spacer"></span>
      <span class="hint">{hint}</span>
    </div>
    <div class="box">
      <span class="prompt">›</span>
      <input
        bind:this={input}
        bind:value={line}
        {onkeydown}
        spellcheck="false"
        autocomplete="off"
        aria-label="Input line"
        placeholder="look · 2:rest · kas:n · party:rest · all:rest · \2:literal"
      />
      <span class="dim help">Enter sends · ↑ history per character · keypad walks</span>
    </div>
  {/if}
</div>

<style>
  .inputline {
    flex: none;
    padding: 6px 8px 8px;
    font-family: var(--font-ui);
    font-size: var(--size-text);
    color: var(--text);
    background: var(--surface-panel);
    border-top: var(--border-panel) var(--line);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    margin-bottom: 6px;
    white-space: nowrap;
    overflow: hidden;
  }
  .spacer {
    flex: 1;
  }
  .dim {
    color: var(--text-dim);
  }
  .who {
    padding: 1px 8px;
    color: var(--text-strong);
    border: var(--border-panel) var(--line-focus);
    border-radius: var(--radius);
  }
  .reach {
    display: inline-flex;
    margin-left: 8px;
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
  }
  button {
    font: inherit;
    font-size: var(--size-small);
    color: var(--text);
    background: transparent;
    border: none;
    border-radius: var(--radius-small);
    padding: 2px 10px;
    cursor: pointer;
  }
  button:hover {
    background: var(--surface-hover);
  }
  button.on {
    color: var(--text-strong);
    background: var(--surface-raised);
  }
  .hint {
    color: var(--emphasis);
    font-size: var(--size-small);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .box {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    background: var(--surface-inset);
    border: var(--border-panel) var(--line-strong);
    border-radius: var(--radius);
  }
  .box:focus-within {
    border-color: var(--line-focus);
  }
  .prompt {
    color: var(--accent);
  }
  input {
    flex: 1;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: var(--size-text);
    color: var(--text-strong);
    background: transparent;
    border: none;
    outline: none;
    caret-color: var(--accent);
  }
  input::placeholder {
    color: var(--text-dim);
  }
  .help {
    font-size: var(--size-small);
  }
  .keys .box {
    border-color: var(--emphasis);
    min-height: 20px;
    overflow: hidden;
  }
  .tag {
    padding: 0 6px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--text-on-fill);
    background: var(--emphasis);
    border-radius: var(--radius-small);
  }
  .keys .top button {
    color: var(--emphasis);
    border: var(--border-panel) var(--emphasis);
  }
  kbd {
    font-family: var(--font-mono);
    font-size: var(--size-small);
    padding: 0 6px;
    color: var(--text-strong);
    background: var(--surface-raised);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
  }
</style>
