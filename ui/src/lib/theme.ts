// Themes (C-165, docs/web-ui.md "Themes"): the page's look is one set of named tokens, CSS
// custom properties on the root, and four values of it, one file each in `src/themes/`. The
// root's `data-theme` attribute picks one; index.html sets it before the page draws, from the
// choice kept in localStorage, so no other theme flashes on load.
//
// The terminal keeps the VGA font and the game's sixteen colours in every theme: Classic uses
// them as they are (`VGA_THEME`); another theme may shift them to stay readable on its own
// background. xterm.js and the map's canvas cannot read CSS, so `terminalTheme` and
// `mapColours` read the same tokens back from the root.

import type { ITheme } from "@xterm/xterm";
import type { MapColours } from "./map";

/** The terminal's font: the IBM VGA 8x16 declared in app.css, with a system monospace behind
 * it. Every theme draws the game in it, and today's tiles and map too. */
export const FONT_FAMILY = '"Px437 IBM VGA 8x16", ui-monospace, Menlo, Consolas, monospace';
export const FONT_NAME = "Px437 IBM VGA 8x16";

/** The 16 colours in xterm's ANSI order, at their VGA values: Classic's terminal. */
export const VGA_THEME: ITheme = {
  background: "#000000",
  foreground: "#aaaaaa",
  cursor: "#aaaaaa",
  cursorAccent: "#000000",
  selectionBackground: "#5555ff80",
  black: "#000000",
  red: "#aa0000",
  green: "#00aa00",
  yellow: "#aa5500",
  blue: "#0000aa",
  magenta: "#aa00aa",
  cyan: "#00aaaa",
  white: "#aaaaaa",
  brightBlack: "#555555",
  brightRed: "#ff5555",
  brightGreen: "#55ff55",
  brightYellow: "#ffff55",
  brightBlue: "#5555ff",
  brightMagenta: "#ff55ff",
  brightCyan: "#55ffff",
  brightWhite: "#ffffff",
};

/** The game's sixteen colours as tokens (`--game-<name>`), in ANSI order, with the xterm key
 * each fills. The first eight are the dark ones, the last eight the light. */
export const GAME_COLOURS = [
  ["black", "black"],
  ["red", "red"],
  ["green", "green"],
  ["brown", "yellow"],
  ["blue", "blue"],
  ["magenta", "magenta"],
  ["cyan", "cyan"],
  ["lightgray", "white"],
  ["darkgray", "brightBlack"],
  ["lightred", "brightRed"],
  ["lightgreen", "brightGreen"],
  ["yellow", "brightYellow"],
  ["lightblue", "brightBlue"],
  ["lightmagenta", "brightMagenta"],
  ["lightcyan", "brightCyan"],
  ["white", "brightWhite"],
] as const satisfies readonly (readonly [string, keyof ITheme])[];

/** The map canvas' colours, by the key of `MapColours` they fill. */
const MAP_TOKENS: Record<keyof MapColours, string> = {
  background: "--map-background",
  room: "--map-room",
  spawn: "--map-spawn",
  exit: "--map-exit",
  exitDim: "--map-exit-dim",
  door: "--map-door",
  here: "--map-here",
  mark: "--map-mark",
  loop: "--map-loop",
  route: "--map-route",
};

/** Every token a theme defines. A component names a colour, a font or a radius only through
 * these (ui/tests/theme.test.ts holds every theme to the whole list). */
export const TOKENS = [
  // Surfaces: the page, a panel or tile, a raised control (a button, the bar), an inset field,
  // an overlay box (help, tips), a hovered row, a best row, the dim behind a dialog.
  "--surface-page",
  "--surface-panel",
  "--surface-raised",
  "--surface-inset",
  "--surface-overlay",
  "--surface-hover",
  "--surface-good",
  "--scrim",
  // Text, on the panel unless named.
  "--text-strong",
  "--text",
  "--text-dim",
  "--text-on-raised",
  "--text-on-raised-accent",
  "--text-on-fill",
  "--text-on-danger",
  // The class badge's text on a light game colour and on a dark one.
  "--badge-on-light",
  "--badge-on-dark",
  // Lines.
  "--line",
  "--line-focus",
  "--line-strong",
  // Accents: links, tabs and hover; headings and picks; quiet information; a footnote mark.
  "--accent",
  "--emphasis",
  "--info",
  "--mark",
  // One colour per state.
  "--state-running",
  "--state-fighting",
  "--state-resting",
  "--state-paused",
  "--state-off",
  "--state-danger",
  "--state-danger-fill",
  "--state-warning",
  "--state-good",
  "--state-fleeing",
  "--state-party",
  "--state-loot",
  "--state-exp",
  "--state-mana",
  "--state-health",
  // The connection badge, where it differs from a state.
  "--conn-connecting",
  "--conn-connected",
  "--conn-logon",
  "--conn-menu",
  "--conn-open",
  "--conn-down",
  // The elements.
  "--element-cold",
  "--element-fire",
  "--element-stone",
  "--element-lightning",
  "--element-water",
  "--element-poison",
  // Type, sizes, corners and borders.
  "--font-ui",
  "--font-mono",
  "--font-display",
  "--font-terminal",
  "--size-text",
  "--size-small",
  "--size-large",
  // The line height of a panel's text, a length (a sticky row is placed by it): the font's
  // 16 px cell in Classic, looser elsewhere.
  "--leading",
  "--radius",
  "--radius-small",
  "--border-panel",
  // The terminal.
  "--term-background",
  "--term-foreground",
  "--term-cursor",
  "--term-selection",
  ...GAME_COLOURS.map(([name]) => `--game-${name}`),
  // The map canvas.
  ...Object.values(MAP_TOKENS),
] as const;

export type ThemeName = "modern" | "cartographer-day" | "cartographer-night" | "classic";

/** The four, in the switcher's order. */
export const THEMES: readonly { name: ThemeName; label: string; note: string }[] = [
  { name: "modern", label: "Modern", note: "Dark and dense" },
  { name: "cartographer-day", label: "Cartographer Day", note: "Chart paper and ink" },
  { name: "cartographer-night", label: "Cartographer Night", note: "The chart on deep navy" },
  { name: "classic", label: "Classic", note: "The VGA font and the 16 DOS colours" },
];

/** Where the choice is kept, for this browser. index.html reads the same key. */
export const STORAGE_KEY = "wayfarer.theme";

/** A browser with no theme chosen opens in Modern (C-176); Classic stays a theme. */
export function defaultTheme(): ThemeName {
  return "modern";
}

export function isTheme(name: unknown): name is ThemeName {
  return THEMES.some((t) => t.name === name);
}

/** The kept choice, or null when there is none or it names no theme. */
export function storedTheme(storage: Pick<Storage, "getItem"> | undefined = safeStorage()): ThemeName | null {
  let value: string | null = null;
  try {
    value = storage?.getItem(STORAGE_KEY) ?? null;
  } catch {
    return null;
  }
  return isTheme(value) ? value : null;
}

/** The theme the page opens in: the kept choice, else Modern. */
export function initialTheme(storage = safeStorage()): ThemeName {
  return storedTheme(storage) ?? defaultTheme();
}

/** Where the old page (C-166) kept the page chosen last: `new`, or `old` for the tiles. The
 * tiles are gone (C-176); the key is read once, for the notice, and removed. */
export const PAGE_KEY = "wayfarer.ui";

/** The words shown to a browser that asked for the old page. */
export const OLD_PAGE_NOTICE = "The old page is gone: its look is the Classic theme.";

/** Whether this visit asked for the old page, by `?ui=old` or the choice kept by the old page:
 * the page then says once that it is gone. The kept choice is removed, so it says so once per
 * browser; `?ui=new` is the page there is and changes nothing. */
export function askedOldPage(
  search: string,
  storage: Pick<Storage, "getItem" | "removeItem"> | undefined = safeStorage(),
): boolean {
  let kept: string | null = null;
  try {
    kept = storage?.getItem(PAGE_KEY) ?? null;
    if (kept !== null) storage?.removeItem(PAGE_KEY);
  } catch {
    // Blocked: only the address says.
  }
  return new URLSearchParams(search).get("ui") === "old" || kept === "old";
}

/** The theme on the root now (index.html sets it before anything draws). */
export function currentTheme(root: HTMLElement = document.documentElement): ThemeName {
  const name = root.dataset.theme;
  return isTheme(name) ? name : initialTheme();
}

type Listener = (name: ThemeName) => void;
const listeners = new Set<Listener>();

/** Called after every switch, for what draws its own colours (the terminal, the map). */
export function onThemeChange(fn: Listener): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

/** Switch at once, with no reload, and keep the choice. */
export function setTheme(
  name: ThemeName,
  root: HTMLElement = document.documentElement,
  storage: Pick<Storage, "setItem"> | undefined = safeStorage(),
): void {
  try {
    storage?.setItem(STORAGE_KEY, name);
  } catch {
    // Private mode or storage full: the switch still holds for this visit.
  }
  applyTheme(name, root);
}

/** Show a theme without keeping it. */
export function applyTheme(name: ThemeName, root: HTMLElement = document.documentElement): void {
  if (root.dataset.theme === name) return;
  root.dataset.theme = name;
  for (const fn of listeners) fn(name);
}

function safeStorage(): Storage | undefined {
  try {
    return globalThis.localStorage;
  } catch {
    return undefined;
  }
}

/** A token's value on the root, trimmed; empty if the theme has none. */
function token(style: CSSStyleDeclaration, name: string): string {
  return style.getPropertyValue(name).trim();
}

/** The xterm.js theme for the theme on the root, from its tokens; VGA for any it lacks. */
export function terminalTheme(root: HTMLElement = document.documentElement): ITheme {
  const style = getComputedStyle(root);
  const read = (name: string, fallback: string | undefined) => token(style, name) || fallback;
  const theme: ITheme = {
    ...VGA_THEME,
    background: read("--term-background", VGA_THEME.background),
    foreground: read("--term-foreground", VGA_THEME.foreground),
    cursor: read("--term-cursor", VGA_THEME.cursor),
    cursorAccent: read("--term-background", VGA_THEME.cursorAccent),
    selectionBackground: read("--term-selection", VGA_THEME.selectionBackground),
  };
  for (const [name, key] of GAME_COLOURS) {
    (theme as Record<string, string | undefined>)[key] = read(`--game-${name}`, VGA_THEME[key] as string);
  }
  return theme;
}

/** Classic's map: the VGA colours today's map has always used. */
export const CLASSIC_MAP: MapColours = {
  background: "#000000",
  room: "#000000",
  /** A dim red for rooms that spawn monsters: VGA red at a third over black. */
  spawn: "#390000",
  exit: "#aaaaaa",
  exitDim: "#555555",
  door: "#aa5500",
  here: "#ffffff",
  mark: "#55ffff",
  loop: "#ffff55",
  route: "#55ff55",
};

/** The map canvas' colours for the theme on the root; Classic's for any it lacks. */
export function mapColours(root: HTMLElement = document.documentElement): MapColours {
  const style = getComputedStyle(root);
  const out = { ...CLASSIC_MAP };
  for (const [key, name] of Object.entries(MAP_TOKENS) as [keyof MapColours, string][]) {
    out[key] = token(style, name) || CLASSIC_MAP[key];
  }
  return out;
}
