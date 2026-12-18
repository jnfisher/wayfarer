// @vitest-environment jsdom
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { inOtherTextField, KEY_ROWS } from "../src/lib/keys";

const squash = (s: string) => s.replace(/\s+/g, " ").trim();

describe("docs/web-ui.md", () => {
  it("has the Keys table of keys.ts, in order", () => {
    const doc = readFileSync(resolve(process.cwd(), "../docs/web-ui.md"), "utf8");
    const section = doc.split("\n## Keys\n")[1].split("\n## ")[0];
    const rows = section
      .split("\n")
      .filter((l: string) => l.startsWith("|") && !l.startsWith("| Key") && !l.startsWith("|---"))
      .map((l: string) => l.split(/(?<!\\)\|/).slice(1, -1).map((c: string) => squash(c.replaceAll("`", ""))));
    expect(rows).toEqual(KEY_ROWS.map((r) => [squash(r.keys), squash(r.does)]));
  });
});

describe("Ctrl+K", () => {
  it("leaves other text fields alone but not the input line or a terminal", () => {
    document.body.innerHTML = `
      <input id="go" /><textarea id="note"></textarea><button id="b"></button>
      <input id="line" aria-label="Input line" />
      <div class="xterm"><textarea id="term"></textarea></div>`;
    const el = (id: string) => document.getElementById(id);
    expect(inOtherTextField(el("go"))).toBe(true);
    expect(inOtherTextField(el("note"))).toBe(true);
    expect(inOtherTextField(el("b"))).toBe(false);
    expect(inOtherTextField(el("line"))).toBe(false);
    expect(inOtherTextField(el("term"))).toBe(false);
    expect(inOtherTextField(document.body)).toBe(false);
    expect(inOtherTextField(null)).toBe(false);
    document.body.innerHTML = "";
  });
});
