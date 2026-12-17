// Each session's xterm, kept for the life of the page (C-167). A tile on today's page and a
// pane on the new one show the same terminal: Terminal.svelte borrows it, moving its element
// into its own box, and gives it back when it goes. So a pane taken off screen, or a switch
// between the pages, keeps the scrollback, the selection and the sink the text arrives by.

import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { WebglAddon } from "@xterm/addon-webgl";
import "@xterm/xterm/css/xterm.css";
import { TERM_COLS, TERM_ROWS } from "./layout";
import type { TerminalSinks } from "./sinks";
import { FONT_FAMILY, FONT_NAME, onThemeChange, terminalTheme } from "./theme";

export interface PooledTerminal {
  term: Terminal;
  fit: FitAddon;
  /** The box xterm was opened in; moved from one owner's host to the next. */
  element: HTMLDivElement;
  /** What the terminal does with a key typed in it: the current owner's (keys mode). */
  onData: ((data: string) => void) | null;
}

interface Entry {
  ready: Promise<PooledTerminal>;
  dispose: () => void;
}

const entries = new Map<string, Entry>();

/** The session's terminal, made on first use. `host` is where it opens the first time: xterm
 * measures its cells on open, so it must be in the page then. */
export function borrowTerminal(session: string, sinks: TerminalSinks, host: HTMLElement): Promise<PooledTerminal> {
  const have = entries.get(session);
  if (have) return have.ready;
  let pooled: PooledTerminal | undefined;
  let detach: (() => void) | undefined;
  let unTheme: (() => void) | undefined;
  let disposed = false;
  function dispose() {
    disposed = true;
    if (!pooled) return;
    unTheme?.();
    detach?.();
    pooled.term.dispose();
    pooled.element.remove();
  }
  const ready = (async () => {
    // Measure with the VGA font, not the fallback.
    await document.fonts.load(`16px "${FONT_NAME}"`).catch(() => undefined);
    const element = document.createElement("div");
    element.className = "pooled-term";
    element.style.position = "absolute";
    element.style.inset = "0";
    host.appendChild(element);
    const term = new Terminal({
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
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(element);
    try {
      const webgl = new WebglAddon();
      webgl.onContextLoss(() => webgl.dispose());
      term.loadAddon(webgl);
    } catch {
      // No WebGL: xterm's DOM renderer carries on.
    }
    pooled = { term, fit, element, onData: null };
    const p = pooled;
    term.onData((data) => p.onData?.(data));
    // The terminal's colours follow the theme at once (the sixteen are the theme's).
    unTheme = onThemeChange(() => (term.options.theme = terminalTheme()));
    detach = sinks.attach(session, { write: (text) => term.write(text), reset: () => term.reset() });
    if (disposed) dispose();
    return p;
  })();
  entries.set(session, { ready, dispose });
  return ready;
}

/** Let go of the terminals of sessions the gateway no longer lists. */
export function keepTerminals(sessions: string[]): void {
  const keep = new Set(sessions);
  for (const [id, entry] of entries) {
    if (keep.has(id)) continue;
    entry.dispose();
    entries.delete(id);
  }
}
