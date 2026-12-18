// Where each session's terminal text goes. The protocol client can deliver output before a
// pane's terminal exists (the font is still loading, say); it waits here until one attaches.
// Each session's text is passed through a ClearHome on the way. What waits is capped per
// session (the oldest text goes first): the Command view shows no terminals, so a session can
// go a long time with nothing attached.

import { ClearHome } from "./clear-home";

export interface TerminalSink {
  write(text: string): void;
  reset(): void;
}

/** How much text waits for a terminal, per session, before the oldest is dropped. */
export const PENDING_CAP = 512 * 1024;

export class TerminalSinks {
  private readonly entries = new Map<
    string,
    { sink?: TerminalSink; pending: string[]; size: number; clear: ClearHome }
  >();

  constructor(private readonly cap = PENDING_CAP) {}

  private entry(session: string) {
    let entry = this.entries.get(session);
    if (!entry) {
      entry = { pending: [], size: 0, clear: new ClearHome() };
      this.entries.set(session, entry);
    }
    return entry;
  }

  write(session: string, text: string): void {
    const entry = this.entry(session);
    text = entry.clear.feed(text);
    if (text === "") return;
    if (entry.sink) entry.sink.write(text);
    else {
      entry.pending.push(text);
      entry.size += text.length;
      while (entry.size > this.cap) {
        const over = entry.size - this.cap;
        const first = entry.pending[0];
        if (first.length <= over) {
          entry.pending.shift();
          entry.size -= first.length;
        } else {
          entry.pending[0] = first.slice(over);
          entry.size -= over;
        }
      }
    }
  }

  reset(session: string): void {
    const entry = this.entry(session);
    entry.pending = [];
    entry.size = 0;
    entry.clear.reset();
    entry.sink?.reset();
  }

  /** Attach a terminal: it gets what is waiting, then everything new. Returns the detach. */
  attach(session: string, sink: TerminalSink): () => void {
    const entry = this.entry(session);
    entry.sink = sink;
    if (entry.pending.length > 0) sink.write(entry.pending.join(""));
    entry.pending = [];
    entry.size = 0;
    return () => {
      if (entry.sink === sink) entry.sink = undefined;
    };
  }
}
