import { describe, expect, it } from "vitest";
import { fitFontSize, fitZoomedFontSize } from "../src/lib/layout";
import { InputHistory } from "../src/lib/input";
import { TerminalSinks } from "../src/lib/sinks";

describe("fitFontSize", () => {
  it("fits 80 columns of an 8x16 font in the width", () => {
    expect(fitFontSize(640)).toBe(16);
    expect(fitFontSize(1279)).toBe(31);
    expect(fitFontSize(500)).toBe(12);
    expect(fitFontSize(100)).toBe(6);
  });
});

describe("fitZoomedFontSize", () => {
  it("keeps 40 rows on a pane shown alone, else fits the width", () => {
    // A wide window: 80 columns would allow 40 px, but 40 rows allow 22.
    expect(fitZoomedFontSize(1600, 900)).toBe(22);
    // A tall, narrow one: the width decides.
    expect(fitZoomedFontSize(640, 2000)).toBe(16);
    expect(fitZoomedFontSize(100, 100)).toBe(6);
  });
});

describe("InputHistory", () => {
  it("walks back and forth through sent lines, keeping the draft", () => {
    const h = new InputHistory();
    expect(h.up("")).toBe("");
    h.push("look");
    h.push("");
    h.push("rest");
    h.push("rest");
    expect(h.up("typ")).toBe("rest");
    expect(h.up("rest")).toBe("look");
    expect(h.up("look")).toBe("look");
    expect(h.down()).toBe("rest");
    expect(h.down()).toBe("typ");
    expect(h.down()).toBe("typ");
  });
});

describe("TerminalSinks", () => {
  it("holds output until a terminal attaches", () => {
    const sinks = new TerminalSinks();
    const got: string[] = [];
    sinks.write("kasimir", "a");
    sinks.write("kasimir", "b");
    const detach = sinks.attach("kasimir", { write: (t) => got.push(t), reset: () => got.push("RESET") });
    sinks.write("kasimir", "c");
    sinks.reset("kasimir");
    detach();
    sinks.write("kasimir", "d");
    expect(got).toEqual(["ab", "c", "RESET"]);
  });

  it("keeps only the newest text while nothing is attached, per session", () => {
    const sinks = new TerminalSinks(10);
    sinks.write("kasimir", "0123");
    sinks.write("kasimir", "4567");
    sinks.write("kasimir", "89ab");
    sinks.write("thorne", "xyz");
    const got: string[] = [];
    sinks.attach("kasimir", { write: (t) => got.push(t), reset: () => {} });
    sinks.attach("thorne", { write: (t) => got.push(t), reset: () => {} });
    expect(got).toEqual(["23456789ab", "xyz"]);
  });
});
