// @vitest-environment jsdom
// The input line's rules (C-167): a line to several, history per character, the keypad and
// keys mode; and the Play view's line sending them.
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { EscEsc, Histories, InputHistory, keyLabel, keypadMove, planLines, SEND_GAP_MS } from "../src/lib/input";
import InputLine from "../src/play/InputLine.svelte";
import Play from "../src/play/Play.svelte";
import type { SessionInfo } from "../src/proto";

// xterm needs a real canvas; these tests only care about the input line.
vi.mock("@xterm/xterm", () => ({
  Terminal: class {
    options: Record<string, unknown> = {};
    rows = 24;
    cols = 80;
    loadAddon() {}
    open() {}
    onData() {}
    focus() {}
    resize() {}
    write() {}
    reset() {}
    dispose() {}
  },
}));
vi.mock("@xterm/addon-fit", () => ({ FitAddon: class { proposeDimensions() { return { cols: 80, rows: 24 }; } } }));
vi.mock("@xterm/addon-webgl", () => ({
  WebglAddon: class {
    constructor() {
      throw new Error("no webgl in tests");
    }
  },
}));
vi.mock("@xterm/xterm/css/xterm.css", () => ({}));

describe("a line to several", () => {
  it("is one line each, in order, a moment apart", () => {
    expect(planLines(["c", "a", "b"], "rest")).toEqual([
      { id: "c", text: "rest", delay: 0 },
      { id: "a", text: "rest", delay: SEND_GAP_MS },
      { id: "b", text: "rest", delay: 2 * SEND_GAP_MS },
    ]);
    expect(planLines([], "rest")).toEqual([]);
  });
});

describe("history", () => {
  it("is per character", () => {
    const h = new Histories();
    h.of("a").push("look");
    h.of("a").push("rest");
    h.of("b").push("gossip hi");
    expect(h.of("a").up("")).toBe("rest");
    expect(h.of("a").up("")).toBe("look");
    expect(h.of("b").up("")).toBe("gossip hi");
    expect(h.of("c").up("draft")).toBe("draft");
    expect(h.of("a")).toBeInstanceOf(InputHistory);
    expect(h.of("a")).toBe(h.of("a"));
  });
});

describe("the keypad", () => {
  it("walks with Num Lock off and types digits with it on", () => {
    expect(keypadMove({ code: "Numpad8", key: "ArrowUp" })).toBe("n");
    expect(keypadMove({ code: "Numpad3", key: "PageDown" })).toBe("se");
    expect(keypadMove({ code: "Numpad8", key: "8" })).toBeNull();
    // The arrow keys themselves are history.
    expect(keypadMove({ code: "ArrowUp", key: "ArrowUp" })).toBeNull();
  });
});

describe("keys mode", () => {
  it("shows each key sent by name", () => {
    expect(["\r", "\x1b", "\x1b[A", "\x1b[B", "+", " ", "\x7f", "\x03", "a"].map(keyLabel)).toEqual([
      "Enter",
      "Esc",
      "↑",
      "↓",
      "+",
      "Space",
      "Bksp",
      "Ctrl+C",
      "a",
    ]);
  });

  it("leaves on Esc twice in a row, quickly", () => {
    const e = new EscEsc(600);
    expect(e.press("\x1b", 0)).toBe(false);
    expect(e.press("\x1b", 300)).toBe(true);
    // Too slow: the second is a first.
    expect(e.press("\x1b", 1000)).toBe(false);
    expect(e.press("\x1b", 2000)).toBe(false);
    // Another key between them.
    expect(e.press("a", 2100)).toBe(false);
    expect(e.press("\x1b", 2200)).toBe(false);
  });
});

describe("the Play view's input line", () => {
  afterEach(cleanup);

  function mount(focusedId = "a", histories = new Histories()) {
    const onsend = vi.fn();
    const onhelp = vi.fn();
    const props = {
      focusedId,
      histories,
      reach: "focused" as const,
      targets: [{ id: focusedId, name: "Asa" }],
      prefixed: false,
      hint: "",
      keysName: null,
      sent: [],
      onreach: vi.fn(),
      onsend,
      onhelp,
      onleavekeys: vi.fn(),
    };
    const r = render(InputLine, props);
    return { ...r, onsend, onhelp, input: screen.getByRole("textbox", { name: "Input line" }) as HTMLInputElement };
  }

  it("sends on Enter, keeps the line in the focused character's history, and ? on an empty line is help", async () => {
    const histories = new Histories();
    const { input, onsend, onhelp } = mount("a", histories);
    await fireEvent.input(input, { target: { value: "2:rest" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(onsend).toHaveBeenCalledWith("2:rest");
    expect(input.value).toBe("");
    expect(histories.of("a").up("")).toBe("2:rest");
    expect(histories.of("b").up("")).toBe("");
    await fireEvent.keyDown(input, { key: "?" });
    expect(onhelp).toHaveBeenCalled();
  });

  it("walks with the keypad on an empty line", async () => {
    const { input, onsend } = mount();
    await fireEvent.keyDown(input, { key: "Home", code: "Numpad7" });
    expect(onsend).toHaveBeenCalledWith("nw");
  });
});

describe("the Play view", () => {
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
  });

  const session = (id: string, name: string): SessionInfo => ({ id, name, server: "local", state: "realm", last_seq: 0 });
  const sessions = [session("a", "Asa"), session("b", "Bree"), session("c", "Cole")];

  function mount() {
    Object.defineProperty(document, "fonts", { value: { load: () => Promise.resolve([]) }, configurable: true });
    vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
    const sendLine = vi.fn();
    const client = { sendLine, sendKeys: vi.fn() } as never;
    const sinks = { attach: () => () => {} } as never;
    render(Play, {
      sessions,
      shown: ["c", "a", "b"],
      order: ["c", "a", "b"],
      focusedId: "a",
      characters: null,
      parties: [],
      names: { a: "Asa", b: "Bree", c: "Cole" },
      plans: {},
      planRefusals: {},
      offline: null,
      client,
      sinks,
      zooms: {},
      fullZooms: {},
      alone: false,
      keysId: null,
      histories: new Histories(),
      onfocus: vi.fn(),
      onhide: vi.fn(),
      onalone: vi.fn(),
      onmap: vi.fn(),
      onhelp: vi.fn(),
      onkeys: vi.fn(),
    });
    return { sendLine, input: screen.getByRole("textbox", { name: "Input line" }) as HTMLInputElement };
  }

  it("sends a line to the three panes shown as three lines, in order, a moment apart", async () => {
    vi.useFakeTimers();
    const { sendLine, input } = mount();
    await fireEvent.click(screen.getByRole("button", { name: "everyone shown" }));
    await fireEvent.input(input, { target: { value: "rest" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(sendLine.mock.calls).toEqual([["c", "rest"]]);
    vi.advanceTimersByTime(2 * SEND_GAP_MS);
    expect(sendLine.mock.calls).toEqual([
      ["c", "rest"],
      ["a", "rest"],
      ["b", "rest"],
    ]);
  });

  it("sends a prefixed line to the pane it names alone", async () => {
    const { sendLine, input } = mount();
    await fireEvent.input(input, { target: { value: "3:look" } });
    expect([...document.querySelectorAll(".inputline .who")].map((e) => e.textContent)).toEqual(["Bree"]);
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(sendLine.mock.calls).toEqual([["b", "look"]]);
  });
});
