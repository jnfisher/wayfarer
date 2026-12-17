// @vitest-environment jsdom
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import ThemeMenu from "../src/ThemeMenu.svelte";
import {
  CLASSIC_MAP,
  defaultTheme,
  GAME_COLOURS,
  initialTheme,
  mapColours,
  onThemeChange,
  PAGE_KEY,
  pageOf,
  setTheme,
  STORAGE_KEY,
  storedTheme,
  terminalTheme,
  THEMES,
  TOKENS,
  VGA_THEME,
  type ThemeName,
} from "../src/lib/theme";

const SRC = join(__dirname, "../src");
const read = (path: string) => readFileSync(join(SRC, path), "utf8");

/** A theme file's tokens, with `var(--x)` resolved within the file (Classic's base included). */
function tokensOf(name: ThemeName): Map<string, string> {
  const raw = new Map<string, string>();
  const css = read(`themes/${name}.css`).replace(/\/\*[\s\S]*?\*\//g, "");
  for (const m of css.matchAll(/(--[a-z0-9-]+)\s*:\s*([^;]+);/g)) raw.set(m[1], m[2].trim());
  const resolve = (v: string, depth = 0): string =>
    depth > 8 ? v : v.replace(/var\((--[a-z0-9-]+)\)/g, (_, n: string) => resolve(raw.get(n) ?? `<${n}?>`, depth + 1));
  return new Map([...raw].map(([k, v]) => [k, resolve(v)]));
}

function luminance(hex: string): number {
  const h = hex.replace("#", "");
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
  const f = (c: number) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

describe("the theme files", () => {
  it("there is one per theme, and app.css imports each", () => {
    const files = readdirSync(join(SRC, "themes")).filter((f) => f.endsWith(".css") && f !== "fonts.css");
    expect(files.sort()).toEqual(THEMES.map((t) => `${t.name}.css`).sort());
    const app = read("app.css");
    for (const f of files) expect(app).toContain(`@import "./themes/${f}";`);
  });

  for (const { name } of THEMES) {
    it(`${name} defines every token, and only those`, () => {
      const tokens = tokensOf(name);
      const missing = TOKENS.filter((t) => !tokens.has(t));
      expect(missing).toEqual([]);
      const extra = [...tokens.keys()].filter((t) => !(TOKENS as readonly string[]).includes(t));
      expect(extra).toEqual([]);
      expect([...tokens.values()].filter((v) => v.includes("<--"))).toEqual([]);
    });

    it(`${name} is selected by its data-theme`, () => {
      expect(read(`themes/${name}.css`)).toContain(`:root[data-theme="${name}"]`);
    });

    it(`${name}'s sixteen game colours are sixteen different colours`, () => {
      const tokens = tokensOf(name);
      const colours = GAME_COLOURS.map(([c]) => tokens.get(`--game-${c}`)!.toLowerCase());
      expect(new Set(colours).size).toBe(16);
    });
  }

  it("Classic is the root's values when no theme is set", () => {
    expect(read("themes/classic.css")).toMatch(/^:root,\n:root\[data-theme="classic"\] \{/m);
  });

  it("Classic's terminal is the VGA palette, unchanged", () => {
    const tokens = tokensOf("classic");
    for (const [name, key] of GAME_COLOURS) expect(tokens.get(`--game-${name}`), name).toBe(VGA_THEME[key]);
    expect(tokens.get("--term-background")).toBe(VGA_THEME.background);
    expect(tokens.get("--term-foreground")).toBe(VGA_THEME.foreground);
    expect(tokens.get("--term-selection")).toBe(VGA_THEME.selectionBackground);
  });

  it("Classic's map is the VGA map", () => {
    const tokens = tokensOf("classic");
    expect(tokens.get("--map-background")).toBe(CLASSIC_MAP.background);
    expect(tokens.get("--map-spawn")).toBe(CLASSIC_MAP.spawn);
    expect(tokens.get("--map-exit-dim")).toBe(CLASSIC_MAP.exitDim);
    expect(tokens.get("--map-route")).toBe(CLASSIC_MAP.route);
  });

  // The game paints backgrounds in black (a line's colours reset with ANSI 40), so black is the
  // terminal's background in every theme and is never read as text.
  for (const { name } of THEMES) {
    it(`${name}'s black is its terminal background`, () => {
      const tokens = tokensOf(name);
      expect(tokens.get("--game-black")).toBe(tokens.get("--term-background"));
    });
  }

  // Classic keeps the game's colours as they are, dark blue on black included; the others may
  // shift them, but only so each reads on their own background. Black is that background.
  for (const { name } of THEMES.filter((t) => t.name !== "classic")) {
    it(`${name}'s terminal colours read on its background: 4.5:1 for the light eight, 3:1 for the dark seven`, () => {
      const tokens = tokensOf(name);
      const bg = tokens.get("--term-background")!;
      const low = GAME_COLOURS.flatMap(([c], i) => {
        if (c === "black") return [];
        const ratio = contrast(tokens.get(`--game-${c}`)!, bg);
        return ratio < (i < 8 ? 3 : 4.5) ? [`${c} ${ratio.toFixed(2)}`] : [];
      });
      expect(low).toEqual([]);
      expect(contrast(tokens.get("--term-foreground")!, bg)).toBeGreaterThanOrEqual(4.5);
    });
  }
});

describe("colours live in the themes", () => {
  /** Every source file under src/, but the themes and theme.ts. */
  function sources(dir = SRC): string[] {
    return readdirSync(dir).flatMap((f) => {
      const p = join(dir, f);
      if (statSync(p).isDirectory()) return p.endsWith("themes") || p.endsWith("proto") ? [] : sources(p);
      return /\.(ts|svelte|css)$/.test(f) && !p.endsWith(join("lib", "theme.ts")) ? [p] : [];
    });
  }

  it("no component names a colour, a font or a radius of its own", () => {
    const found: string[] = [];
    for (const p of sources()) {
      readFileSync(p, "utf8")
        .split("\n")
        .forEach((line, i) => {
          const code = line.replace(/\/\/.*$|\/\*.*?\*\//g, "");
          if (
            /#[0-9a-fA-F]{3,8}\b(?![-\w])|\b(rgba?|hsla?)\(/.test(code) ||
            /font-family:(?!\s*(var\(|inherit))/.test(code) ||
            /border-radius:(?!\s*var\()/.test(code) ||
            /--vga-/.test(code)
          ) {
            found.push(`${p.slice(SRC.length + 1)}:${i + 1}: ${line.trim()}`);
          }
        });
    }
    expect(found).toEqual([]);
  });
});

describe("choosing a theme", () => {
  beforeEach(() => {
    localStorage.clear();
    delete document.documentElement.dataset.theme;
  });
  afterEach(() => cleanup());

  it("today's page starts in Classic, the new page in Modern", () => {
    expect(defaultTheme("today")).toBe("classic");
    expect(defaultTheme("new")).toBe("modern");
    expect(pageOf("")).toBe("today");
    expect(pageOf("?ui=new")).toBe("new");
    expect(initialTheme("today")).toBe("classic");
    expect(initialTheme("new")).toBe("modern");
  });

  it("a choice made is stored, applied at once and wins for both pages", () => {
    const seen: string[] = [];
    const off = onThemeChange((n) => seen.push(n));
    setTheme("cartographer-night");
    off();
    setTheme("modern");
    expect(document.documentElement.dataset.theme).toBe("modern");
    expect(localStorage.getItem(STORAGE_KEY)).toBe("modern");
    expect(seen).toEqual(["cartographer-night"]);
    expect(storedTheme()).toBe("modern");
    expect(initialTheme("today")).toBe("modern");
    expect(initialTheme("new")).toBe("modern");
  });

  it("an unknown stored name falls back to the default", () => {
    localStorage.setItem(STORAGE_KEY, "solarized");
    expect(storedTheme()).toBeNull();
    expect(initialTheme("today")).toBe("classic");
    expect(initialTheme("new")).toBe("modern");
  });

  it("storage that throws is no choice, and a switch still applies", () => {
    const broken = {
      getItem: () => {
        throw new Error("denied");
      },
      setItem: () => {
        throw new Error("denied");
      },
    };
    expect(initialTheme("today", broken as unknown as Storage)).toBe("classic");
    setTheme("cartographer-day", document.documentElement, broken);
    expect(document.documentElement.dataset.theme).toBe("cartographer-day");
  });

  // index.html picks the theme before the page's script loads; it must agree with theme.ts.
  it("index.html's early script picks what initialTheme picks", () => {
    const html = readFileSync(join(__dirname, "../index.html"), "utf8");
    const script = html.match(/<script>([\s\S]*?)<\/script>/)![1];
    // [kept theme, kept page, address]
    const cases: [string | null, string | null, string][] = [
      [null, null, ""],
      [null, null, "?ui=new"],
      [null, null, "?ui=old"],
      [null, "new", ""],
      [null, "new", "?ui=old"],
      [null, "old", "?ui=new"],
      ["cartographer-day", null, ""],
      ["cartographer-night", null, "?ui=new"],
      ["nonsense", null, ""],
      ["nonsense", null, "?ui=new"],
      ["nonsense", "new", ""],
    ];
    for (const [stored, kept, search] of cases) {
      localStorage.clear();
      if (stored) localStorage.setItem(STORAGE_KEY, stored);
      if (kept) localStorage.setItem(PAGE_KEY, kept);
      document.documentElement.removeAttribute("data-theme");
      window.history.replaceState(null, "", `/${search}`);
      new Function(script)();
      expect(document.documentElement.dataset.theme, `${stored} ${kept} ${search}`).toBe(initialTheme(pageOf(search)));
    }
    window.history.replaceState(null, "", "/");
  });

  it("the terminal and the map take their colours from the root's tokens", () => {
    const root = document.documentElement;
    root.style.setProperty("--game-red", "#123456");
    root.style.setProperty("--term-background", "#fbf7ea");
    root.style.setProperty("--map-route", "#a0285f");
    try {
      const t = terminalTheme(root);
      expect(t.red).toBe("#123456");
      expect(t.background).toBe("#fbf7ea");
      expect(t.green).toBe(VGA_THEME.green);
      expect(mapColours(root).route).toBe("#a0285f");
      expect(mapColours(root).loop).toBe(CLASSIC_MAP.loop);
    } finally {
      root.removeAttribute("style");
    }
  });

  it("the switcher lists the four by name, ticks the current one and switches", async () => {
    document.documentElement.dataset.theme = "classic";
    render(ThemeMenu);
    await fireEvent.click(screen.getByRole("button", { name: "theme" }));
    const items = screen.getAllByRole("menuitemradio");
    expect(items.map((b) => b.textContent!.trim())).toEqual([
      "Modern",
      "Cartographer Day",
      "Cartographer Night",
      "✓ Classic",
    ]);
    await fireEvent.click(items[1]);
    expect(document.documentElement.dataset.theme).toBe("cartographer-day");
    expect(localStorage.getItem(STORAGE_KEY)).toBe("cartographer-day");
    expect(screen.queryByRole("menu")).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "theme" }));
    expect(screen.getByRole("menuitemradio", { checked: true }).textContent!.trim()).toBe("✓ Cartographer Day");
  });
});
