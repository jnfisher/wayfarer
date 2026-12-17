// The input line's rules: a command history per tile or character (Up and Down, like a shell),
// and for the Play view's one line (C-167) a line to several, the keypad and keys mode.

export class InputHistory {
  private readonly lines: string[] = [];
  /** Where Up/Down are: `lines.length` means the line being typed. */
  private pos = 0;
  /** What was being typed before the first Up. */
  private draft = "";

  constructor(private readonly max = 500) {}

  /** A line was sent: remember it (not blank lines, not the same line twice running). */
  push(line: string): void {
    if (line.trim() !== "" && this.lines.at(-1) !== line) {
      this.lines.push(line);
      if (this.lines.length > this.max) this.lines.shift();
    }
    this.reset();
  }

  /** Back to the line being typed, empty (a line went, wherever it is kept). */
  reset(): void {
    this.pos = this.lines.length;
    this.draft = "";
  }

  /** The line before; `current` is what the input holds now. */
  up(current: string): string {
    if (this.pos === this.lines.length) this.draft = current;
    if (this.pos > 0) this.pos -= 1;
    return this.lines[this.pos] ?? current;
  }

  /** The line after, back to the draft at the end. */
  down(): string {
    if (this.pos < this.lines.length) this.pos += 1;
    return this.pos === this.lines.length ? this.draft : this.lines[this.pos];
  }
}

/** Each character's history, for the Play view's one input line (C-167): Up and Down go
 * through the focused character's lines, whoever else a line went to. */
export class Histories {
  private readonly byId = new Map<string, InputHistory>();

  of(id: string): InputHistory {
    let h = this.byId.get(id);
    if (!h) {
      h = new InputHistory();
      this.byId.set(id, h);
    }
    return h;
  }
}

/** How far apart a line to several goes to each (C-167): "a moment", in the roster's order. */
export const SEND_GAP_MS = 150;

export interface PlannedLine {
  id: string;
  text: string;
  /** After the first, in ms. */
  delay: number;
}

/** A line to several characters: one line each, as if typed in its own line, a moment apart in
 * the order given. */
export function planLines(ids: string[], text: string, gap = SEND_GAP_MS): PlannedLine[] {
  return ids.map((id, i) => ({ id, text, delay: i * gap }));
}

/** What goes to each character from the one input line, in the order it was typed (C-167). A
 * line to several is staggered by `planLines`, so a character's lines could cross if each line
 * kept its own clock: `rest` to four puts the third at +300 ms, and `party:stand` straight after
 * would reach it at +0. Here each character has a queue: a line goes no sooner than its place in
 * the stagger and no sooner than a gap after that character's line before; a keys-mode key goes
 * after whatever that character still has waiting. The queue is drained by timers, so a late
 * timer (a background tab) delays a character's sends but never reorders them. */
export class Outbox {
  /** When each character's next line may go. */
  private readonly free = new Map<string, number>();
  private readonly queues = new Map<string, { at: number; send: () => void }[]>();

  constructor(
    private readonly gap = SEND_GAP_MS,
    private readonly now: () => number = () => Date.now(),
    private readonly timer: (f: () => void, ms: number) => void = (f, ms) => void setTimeout(f, ms),
  ) {}

  /** One line to each of `ids`, in that order, a moment apart. */
  lines(ids: string[], text: string, send: (id: string, text: string) => void): void {
    const t = this.now();
    for (const p of planLines(ids, text, this.gap)) {
      const at = Math.max(t + p.delay, this.free.get(p.id) ?? -Infinity);
      this.free.set(p.id, at + this.gap);
      this.push(p.id, at, () => send(p.id, p.text));
    }
  }

  /** A key for `id`: now, or after the lines it still has waiting. */
  key(id: string, send: () => void): void {
    this.push(id, -Infinity, send);
  }

  private push(id: string, at: number, send: () => void): void {
    let q = this.queues.get(id);
    if (!q) {
      q = [];
      this.queues.set(id, q);
    }
    q.push({ at, send });
    // A longer queue already has its head waiting on a timer.
    if (q.length === 1) this.drain(id);
  }

  private drain(id: string): void {
    const q = this.queues.get(id);
    while (q && q.length > 0) {
      const wait = q[0].at - this.now();
      if (wait > 0) {
        this.timer(() => this.drain(id), wait);
        return;
      }
      q.shift()?.send();
    }
  }
}

/** The keypad without Num Lock (its keys read as arrows, Home, Page Up...): a direction on an
 * empty line, as MegaMud's keypad walked (docs/plan/05-ui.md "Input"). With Num Lock on the
 * keypad types digits, as any key does. */
const KEYPAD: Record<string, string> = {
  Numpad8: "n",
  Numpad2: "s",
  Numpad6: "e",
  Numpad4: "w",
  Numpad9: "ne",
  Numpad7: "nw",
  Numpad3: "se",
  Numpad1: "sw",
};

/** The move a keypad key walks, or null (a digit typed, or any other key). */
export function keypadMove(e: { code: string; key: string }): string | null {
  const move = KEYPAD[e.code];
  return move && !/^\d$/.test(e.key) ? move : null;
}

/** A key sent in keys mode, as the input line shows it. */
export function keyLabel(data: string): string {
  switch (data) {
    case "\r":
      return "Enter";
    case "\x1b":
      return "Esc";
    case "\x1b[A":
    case "\x1bOA":
      return "↑";
    case "\x1b[B":
    case "\x1bOB":
      return "↓";
    case "\x1b[C":
    case "\x1bOC":
      return "→";
    case "\x1b[D":
    case "\x1bOD":
      return "←";
    case " ":
      return "Space";
    case "\t":
      return "Tab";
    case "\x7f":
    case "\b":
      return "Bksp";
  }
  if (data.length === 1) {
    const code = data.charCodeAt(0);
    if (code < 0x20) return `Ctrl+${String.fromCharCode(code + 0x40)}`;
    return data;
  }
  // A paste, or a key xterm sends as a sequence: what it holds, shortened.
  return data.length > 12 ? `${data.slice(0, 11)}…` : data;
}

/** Keys mode's way out by keyboard: Esc twice within `windowMs`. The first Esc goes to the game
 * (an editor's cancel); the second leaves keys mode and is not sent. */
export class EscEsc {
  private last = -Infinity;

  constructor(private readonly windowMs = 600) {}

  /** A key typed in keys mode at `now`: true when it is the second Esc. */
  press(data: string, now: number): boolean {
    if (data !== "\x1b") {
      this.last = -Infinity;
      return false;
    }
    if (now - this.last <= this.windowMs) {
      this.last = -Infinity;
      return true;
    }
    this.last = now;
    return false;
  }
}
