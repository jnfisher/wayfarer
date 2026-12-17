<script lang="ts">
  // A character's terminal (C-167): 80 columns of the VGA font fitted to the box, rows to fill
  // its height, scrollback and selection. Used by today's tiles and the new page's panes; the
  // xterm itself is the session's for the life of the page (lib/terminals.ts), so moving it
  // between them keeps everything it shows.
  import { onMount } from "svelte";
  import { TERM_COLS, TERM_ROWS, fitFontSize, fitZoomedFontSize } from "./lib/layout";
  import type { TerminalSinks } from "./lib/sinks";
  import { borrowTerminal, type PooledTerminal } from "./lib/terminals";

  let {
    session,
    sinks,
    zoom,
    full = false,
    keys = false,
    onkey,
    onready,
  }: {
    session: string;
    sinks: TerminalSinks;
    /** Font size steps above (or below) "fit to the box". */
    zoom: number;
    /** Zoomed to fill the window (Alt+Z): the font is kept small enough for more rows of text. */
    full?: boolean;
    /** Keys mode: what is typed in the terminal goes to `onkey`. */
    keys?: boolean;
    onkey?: (data: string) => void;
    /** The terminal is open and can take the focus. */
    onready?: () => void;
  } = $props();

  let host: HTMLDivElement;
  let pooled = $state<PooledTerminal | undefined>(undefined);
  const handler = (data: string) => {
    if (keys) onkey?.(data);
  };

  onMount(() => {
    let gone = false;
    let observer: ResizeObserver | undefined;
    borrowTerminal(session, sinks, host).then((p) => {
      if (gone) return;
      // Take it from wherever it was (the other page, or a pane taken off screen).
      if (p.element.parentElement !== host) host.appendChild(p.element);
      p.onData = handler;
      pooled = p;
      refit();
      observer = new ResizeObserver(() => refit());
      observer.observe(host);
      onready?.();
    });
    return () => {
      gone = true;
      observer?.disconnect();
      if (pooled?.onData === handler) pooled.onData = null;
    };
  });

  /** Size the font so 80 columns fill the box's width (plus the zoom), rows to fill its height.
   * Zoomed to the window, the font stops growing where fewer than `ZOOMED_ROWS` rows would show. */
  function refit() {
    const p = pooled;
    if (!p || host.clientWidth === 0 || p.element.parentElement !== host) return;
    const { term, fit } = p;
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
    if (pooled) pooled.term.options.disableStdin = !keys;
  });

  /** Put the keyboard in the terminal (keys mode). */
  export function focus() {
    pooled?.term.focus();
  }
</script>

<div class="term" class:full bind:this={host}></div>

<style>
  .term {
    position: relative;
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
</style>
