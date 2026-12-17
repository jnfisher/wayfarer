// @vitest-environment jsdom
import { cleanup, render } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  BAR_CELLS,
  DROP_ORDER,
  ROOM_MIN,
  SHORT_BAR_CELLS,
  bar,
  barSize,
  controlsWidth,
  expText,
  fitHeader,
  fixedWidth,
  itemWidths,
  levelClass,
  noMana,
  rulesBadge,
  type HeaderText,
} from "../src/lib/header";
import type { CharacterState } from "../src/proto";

// xterm needs a real canvas; the header tests only look at the header.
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

import Tile from "../src/Tile.svelte";

const FULL: CharacterState = {
  name: "Waydeva",
  class: "Warrior",
  level: 3,
  hp: 28,
  hp_max: 40,
  mana: 0,
  mana_max: 0,
  exp: 1230,
  exp_percent: 45,
  room_title: "Town Square",
};

describe("bar", () => {
  it("is ten blocks, coloured by thirds", () => {
    expect(bar(28, 40)).toEqual({ full: "███████", empty: "░░░", tone: "good", text: "28/40" });
    expect(bar(20, 40)).toMatchObject({ full: "█████", tone: "warn" });
    expect(bar(10, 40)).toMatchObject({ full: "███", tone: "bad" });
    expect(bar(40, 40)).toMatchObject({ full: "██████████", empty: "" });
  });

  it("shows a sliver for any HP left, none below zero", () => {
    expect(bar(1, 100).full).toBe("█");
    expect(bar(-3, 40)).toMatchObject({ full: "", empty: "░░░░░░░░░░", tone: "bad", text: "-3/40" });
  });

  it("is empty with -- until the maximum is known", () => {
    expect(bar(28, undefined)).toEqual({ full: "", empty: "░░░░░░░░░░", tone: "none", text: "28/--" });
    expect(bar(undefined, undefined).text).toBe("--/--");
    expect(bar(0, 0)).toMatchObject({ tone: "none", text: "0/0" });
    // A short bar: five blocks.
    expect(bar(28, 40, 5)).toMatchObject({ full: "████", empty: "░", text: "28/40" });
  });
});

describe("expText", () => {
  it("groups thousands and adds the percent", () => {
    expect(expText({ exp: 1230, exp_percent: 45 })).toBe("1,230 (45%)");
    expect(expText({ exp: 1230 })).toBe("1,230");
    expect(expText({})).toBe("--");
  });
});

describe("the rule-set badge", () => {
  it("shows 1.20 once detected, and nothing while unknown or on 1.11p", () => {
    const c = (rules?: string): CharacterState => ({
      level: 3,
      class: "Warrior",
      ...(rules ? { rule_set: { rules, probes: 1, help: [] } } : {}),
    });
    expect(rulesBadge(c("1.20"))).toBe("1.20");
    expect(levelClass(c("1.20"))).toBe("L3 Warrior 1.20");
    expect(rulesBadge(c("unknown"))).toBe("");
    expect(levelClass(c("unknown"))).toBe("L3 Warrior");
    expect(levelClass(c("1.11p"))).toBe("L3 Warrior");
    expect(levelClass(c())).toBe("L3 Warrior");
  });

  it("counts in the header's widths", () => {
    const h = (rules: string): HeaderText => ({
      number: 1,
      name: "Waydeva",
      server: "s",
      state: "realm",
      character: { level: 3, class: "Warrior", rule_set: { rules, probes: 1, help: [] } },
    });
    expect(itemWidths(h("1.20")).level! - itemWidths(h("1.11p")).level!).toBe(5);
  });
});

describe("fitHeader", () => {
  const h: HeaderText = { number: 1, name: "Waydeva", server: "127.0.0.1:2323", state: "realm", character: FULL };
  const w = itemWidths(h);
  const first = () => fixedWidth(h) + DROP_ORDER.reduce((a, i) => a + (w[i] ?? 0), 0);

  it("keeps everything when it fits, or before the header is measured", () => {
    expect([...fitHeader(h, 200)].sort()).toEqual(["exp", "hp", "level", "mana", "server"]);
    expect(fitHeader(h, 0).size).toBe(5);
  });

  it("shortens the bars first, then drops the first row from the right: exp, mana, hp, level", () => {
    const cols = Math.max(first(), controlsWidth(h) + w.server!);
    expect([...fitHeader(h, cols)].sort()).toEqual(["exp", "hp", "level", "mana", "server"]);
    expect(barSize(h, cols)).toBe(BAR_CELLS);
    // A cell short: the bars shrink and the exp stays.
    expect(barSize(h, first() - 1)).toBe(SHORT_BAR_CELLS);
    expect(fitHeader(h, first() - 1).has("exp")).toBe(true);
    // Short of the room the short bars leave: the exp goes.
    const short = itemWidths(h, SHORT_BAR_CELLS);
    const shortRow = fixedWidth(h) + DROP_ORDER.reduce((a, i) => a + (short[i] ?? 0), 0);
    expect(shortRow).toBe(first() - 2 * (BAR_CELLS - SHORT_BAR_CELLS));
    expect(fitHeader(h, shortRow).has("exp")).toBe(true);
    expect(fitHeader(h, shortRow - 1).has("exp")).toBe(false);
    expect([...fitHeader(h, fixedWidth(h) + short.level!)]).toEqual(["level"]);
    expect(fitHeader(h, 10).size).toBe(0);
  });

  it("has no mana bar for a character with no mana, so the exp fits", () => {
    // Penny, a Witchunter: `[HP=177]:`, no mana known. The MA bar would only say `--/--`.
    const penny: HeaderText = {
      number: 1,
      name: "Penny",
      server: "127.0.0.1:2323",
      state: "realm",
      character: { class: "Witchunter", level: 15, hp: 177, hp_max: 196, exp: 2370120, exp_percent: 257, prompt_form: "hp" },
    };
    expect(noMana(penny.character!)).toBe(true);
    expect(itemWidths(penny).mana).toBeUndefined();
    expect([...fitHeader(penny, 80)].sort()).toEqual(["exp", "hp", "level", "server"]);
    // A caster whose mana is not read yet keeps its bar.
    expect(noMana({ prompt_form: "hp_mana" })).toBe(false);
    expect(noMana({})).toBe(false);
    expect(noMana({ prompt_form: "hp", mana_max: 40 })).toBe(false);
  });

  it("drops the server from the second row before the room gets under its least", () => {
    const cols = controlsWidth(h) + w.server!;
    expect(fitHeader(h, cols).has("server")).toBe(true);
    expect(fitHeader(h, cols - 1).has("server")).toBe(false);
    // The party chip takes room too.
    expect(fitHeader(h, cols, 20).has("server")).toBe(false);
    expect(controlsWidth(h)).toBeGreaterThan(ROOM_MIN);
  });

  it("has only the server to drop without a brain", () => {
    const m0 = { ...h, character: null };
    expect([...fitHeader(m0, 200)]).toEqual(["server"]);
    expect(fitHeader(m0, 20).size).toBe(0);
  });

  it("counts the cells of the first row's design line", () => {
    // From ╔ to ╗ with the fill at its narrowest.
    // The class badge (C-106) after the number: " ♠ WAR " with a space before it.
    const line = "╔═ 1  ♠ WAR  Waydeva  L3 Warrior ═ HP ███████░░░ 28/40  MA ░░░░░░░░░░ 0/0 ═ 1,230 (45%) ═ ═╗";
    expect(first()).toBe([...line].length);
  });
});

describe("the tile header", () => {
  const client = { sendLine: vi.fn(), sendKeys: vi.fn() } as never;
  const sinks = { attach: () => () => {} } as never;
  const info = { id: "a", name: "Waydeva", server: "127.0.0.1:2323", state: "realm", last_seq: 0 } as const;

  beforeEach(() => {
    Object.defineProperty(document, "fonts", { value: { load: () => Promise.resolve([]) }, configurable: true });
    vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
  });
  afterEach(cleanup);

  function header(character: CharacterState | null | undefined) {
    const props = { info, number: 1, focused: false, zoom: 0, offline: null, client, sinks, onfocus() {}, onhelp() {} };
    const { container } = render(Tile, character === undefined ? props : { ...props, character });
    // Both rows: the frame's top and the controls under it.
    const el = container.querySelector("section")!;
    const text = (cls: string) => [...el.querySelectorAll(`.${cls}`)].map((s) => s.textContent);
    return { el, text };
  }

  it("shows the whole snapshot", () => {
    const { el, text } = header(FULL);
    expect(text("name")).toEqual([" Waydeva"]);
    expect(text("level")).toEqual(["  L3 Warrior"]);
    expect(text("label")).toEqual(["HP ", "  MA "]);
    expect(text("full")).toEqual(["███████", ""]);
    expect(text("empty")).toEqual(["░░░", "░░░░░░░░░░"]);
    expect(text("nums")).toEqual([" 28/40", " 0/0"]);
    expect([...el.querySelectorAll(".bar")].map((b) => b.className.split(" ")[1])).toEqual(["good", "none"]);
    expect(text("exp")).toEqual(["1,230 (45%)"]);
    expect(text("room")).toEqual(["Town Square"]);
    expect(text("server")).toEqual(["127.0.0.1:2323"]);
    expect(text("badge")).toEqual(["realm"]);
    expect(text("nobrain")).toEqual([]);
  });

  it("shows -- for an empty snapshot", () => {
    const { text } = header({});
    expect(text("level")).toEqual(["  L-- --"]);
    expect(text("nums")).toEqual([" --/--", " --/--"]);
    expect(text("full")).toEqual(["", ""]);
    expect(text("exp")).toEqual(["--"]);
    expect(text("room")).toEqual(["--"]);
    expect(text("nobrain")).toEqual([]);
  });

  it("is the M0 header plus `no brain` without a brain", () => {
    for (const character of [null, undefined]) {
      const { el, text } = header(character);
      expect(el.querySelector(".level, .bar, .exp")).toBeNull();
      expect(text("room")).toEqual([""]);
      expect(text("server")).toEqual(["127.0.0.1:2323"]);
      expect(text("nobrain")).toEqual([" no brain"]);
      cleanup();
    }
  });

  it("shows the class badge after the number, in the class's colours (C-106)", () => {
    const { el, text } = header(FULL);
    expect(text("classbadge")).toEqual([" ♠ WAR "]);
    const badge = el.querySelector(".classbadge") as HTMLElement;
    expect(badge.style.background).toBe("var(--game-lightred)");
    expect(badge.style.color).toBe("var(--badge-on-light)");
    expect(badge.title).toBe("Warrior");
    expect(badge.previousElementSibling!.previousElementSibling!.classList.contains("num")).toBe(true);
    cleanup();
    // No class read yet: no badge, and no cells kept for one.
    expect(header({}).text("classbadge")).toEqual([]);
  });

  it("starts with ╔ and ends with ╗", () => {
    const top = header(FULL).el.querySelector("header")!;
    expect(top.firstElementChild!.textContent).toBe("╔═ ");
    expect(top.lastElementChild!.textContent).toBe("═╗");
  });
});
