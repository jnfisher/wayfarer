// The table of wayfarer's own keys and controls (`KEY_ROWS`, C-175). Help.svelte renders it, the
// key handlers in App.svelte read their key names from here, and tests/keys.test.ts keeps the
// "Keys" table in docs/web-ui.md in step with it.

import type { SessionState } from "../proto";
import { PAUSE_KEY } from "./bot";

export interface KeyRow {
  keys: string;
  does: string;
  group: string;
}

/** The page's keys and controls (C-175): its help and the table "Keys" in docs/web-ui.md. */
export const KEY_ROWS: KeyRow[] = [
  {
    group: "Views",
    keys: "Command, Play, Damage, Combat on the top bar",
    does: "Show that view; a panel open over the view closes. The page opens on Command",
  },
  { group: "Views", keys: "Double-click a card on Command", does: "Play on that character alone" },
  {
    group: "Views",
    keys: "Alt+1 to Alt+6",
    does: "Focus the card (Command, Damage, Combat) or the pane (Play) of that number (on a Mac, Option)",
  },
  { group: "Views", keys: "Alt+S", does: "The Combat view on the focused character (on a Mac, Option)" },
  {
    group: "Views",
    keys: "Alt+T, Settings in the menu, or Settings… in a pane's ⋯",
    does: "The settings view on the focused character (or that pane's); Alt+T again goes back to the view it was opened over (on a Mac, Option)",
  },
  {
    group: "Panels",
    keys: "Menu on the top bar",
    does: "Every panel and the theme switcher; the one open now is marked",
  },
  {
    group: "Panels",
    keys: "Alt+P",
    does: "The parties over the view: pick a leader, tick its followers, save; guards, attacks last, sysop goto, re-sync and a line for every member (on a Mac, Option)",
  },
  {
    group: "Panels",
    keys: "Alt+B",
    does: "The blessings over the view: tick the lasting spells each character keeps on itself and on the others; ● marks one that is on (on a Mac, Option)",
  },
  {
    group: "Panels",
    keys: "Alt+E",
    does: "The gear planner over the view on the focused character, its picker at the top for another: every weapon it could use, scored by attack, bash and smash (on a Mac, Option)",
  },
  {
    group: "Panels",
    keys: "Alt+A",
    does: "The accounts over the view: servers, characters, BBS users and passwords; Save applies them at once (on a Mac, Option)",
  },
  {
    group: "Panels",
    keys: "Alt+D",
    does: "The dev panel over the view on the focused character, the names at its top for another: its events, unclassified lines and the brain (on a Mac, Option)",
  },
  { group: "Panels", keys: "Monster rules in the menu", does: "The settings view at its Monster rules section" },
  {
    group: "Panels",
    keys: "? on an empty input line, Help in the menu or in a pane's ⋯",
    does: "This help over the view",
  },
  {
    group: "Panels",
    keys: "Esc, or the panel's key again",
    does: "Close the panel open over the view; Esc in a text box of the panel leaves the box first",
  },
  {
    group: "The pane",
    keys: "Off, Stay, the route, Boss on a pane's second row (and the focused card's)",
    does: "What the bot does, exactly one lit: Off pauses (F9); Stay starts it, or drops the route and stays on (F10); a paused route goes on, its ✕ drops it; Route… opens the map's loops and go box; Boss is boss fight mode for the party, Shift+click for the character alone",
  },
  {
    group: "The pane",
    keys: "Combat, Flee when low",
    does: "The two switches: Combat off attacks nothing and does not fight back; Flee when low is on with Start, a loop or a Go to, struck through in boss fight mode",
  },
  {
    group: "The pane",
    keys: "⋯ on a pane",
    does: "The server's address, the errands, Sysop goto, Log off, Settings…, Show alone, Minimise and Help",
  },
  {
    group: "The pane",
    keys: "Reader, Terminal on a pane's header",
    does: "The pane's body: the game drawn as a page in the theme's type, or the terminal; kept per character",
  },
  {
    group: "The pane",
    keys: "The party chip on a pane's header",
    does: "Leading, Following or Separated; click it to leave the party, or to join one",
  },
  {
    group: "The pane",
    keys: "The roster's ticks; 1 up, Fighters, Party, All",
    does: "Who is on screen in Play, one to six; a click on a row focuses that character",
  },
  {
    group: "The pane",
    keys: "Alt+Z",
    does: "The focused pane alone, or every pane again (on a Mac, Option)",
  },
  {
    group: "The pane",
    keys: "Ctrl +, Ctrl -, Ctrl 0",
    does: "The focused pane's font larger, smaller, or back to fit",
  },
  {
    group: "The input line",
    keys: "Enter",
    does: "Sends the line to the focused character, or to those Typing to names (an empty line sends just Enter)",
  },
  { group: "The input line", keys: "Up, Down", does: "The focused character's command history" },
  {
    group: "The input line",
    keys: "Typing to",
    does: "The focused pane or card, everyone shown (every card on Command), or the whole party",
  },
  {
    group: "The input line",
    keys: "2:, kas:, party:, all: before a line",
    does:
      "Send that line alone to the second pane or card, to the one character whose name starts kas, to the focused character's party, or to everyone in the realm; a line starting \\ is sent without it, as typed",
  },
  {
    group: "The input line",
    keys: "The keypad with Num Lock off, on an empty line",
    does: "Walk: 8 north, 2 south, 4 west, 6 east, 7, 9, 1 and 3 the diagonals",
  },
  {
    group: "Keys mode",
    keys: "Ctrl+K, or a pane's Keys",
    does: "In Play, every key typed goes to the focused pane's game, for the character editor and Hit any key; the input line shows what was sent",
  },
  {
    group: "Keys mode",
    keys: "Esc Esc, Ctrl+K or Keys again",
    does: "Back to the input line (one Esc goes to the game)",
  },
  {
    group: "The map",
    keys: "Alt+M, Map on a pane or in the menu, Map · M on Command",
    does: "The map panel on the focused character, or closed: Pop over floats it, Pin docks it on the right (on a Mac, Option)",
  },
  {
    group: "The map",
    keys: "Alt+G, or Route… on a pane",
    does: "The map on its go box: type part of the name of a room, a shop, bank or trainer, or a monster (on a Mac, Option)",
  },
  {
    group: "The map",
    keys: "Up, Down, Enter in the go box",
    does: "Choose a row and walk there; a boss lair's row has a ticked stop short box",
  },
  {
    group: "The map",
    keys: "Click a room, or a marked exit",
    does: "Its card: Go here, Add to loop, Centre here; an exit's Go through, Stop short, Show where it leads. A double click on a room is Go here",
  },
  {
    group: "The map",
    keys: "Wheel or pinch, drag, the zoom buttons",
    does: "Zoom about the pointer, pan, or ease to Close, Room, Street, Area, Region, Far; Centre follows the character again",
  },
  {
    group: "The map",
    keys: "loops, beside go",
    does: "The loops nearest the character: walk once walks it, run hunts round it (untick a stop to pass it by)",
  },
  { group: "The map", keys: "Esc in the map", does: "Close a card first, then the panel" },
  {
    group: "The bot",
    keys: "F9",
    does: "Pause the focused character's loop or Go to and go on with it; with neither, turn the bot off and on where it stands",
  },
  {
    group: "The bot",
    keys: "F10",
    does: "Drop the focused character's loop or Go to: it plays on where it is; with neither, turn the bot off, or on",
  },
  {
    group: "The bot",
    keys: "Shift+F9, or Pause all on the top bar",
    does: "Pause every bot that is running; again puts back exactly the ones it paused (the button reads Resume and how many it holds)",
  },
  {
    group: "The bot",
    keys: "Alt+K",
    does: "Boss fight mode on or off for the focused character's whole party (or the character, out of one) (on a Mac, Option)",
  },
];

export const BADGE_MEANINGS: Record<SessionState, string> = {
  connecting: "opening the telnet connection to the game",
  connected: "connected, no logon script running (log on by hand)",
  logon: "the logon script is answering the game's prompts",
  menu: "at the game's main menu",
  realm: "in the realm, playing",
  lost: "the connection dropped; the gateway is reconnecting",
  closed: "logged off or given up (the pane says why)",
};

export const FILES_HELP = [
  "wayfarer.toml and credentials.toml: the data directory (on macOS ~/Library/Application Support/wayfarer/, on Linux ~/.local/share/wayfarer/), or the directory of the file given to `wayfarer gateway --config`",
  "logs: logs/<character id>/ in the same directory (output.log, raw.bin, sent.bin, ...); a day that has ended is in a directory named for it, gzipped a day later and deleted after 90 days ([logs] keep_days in wayfarer.toml)",
];

export const INPUT_VS_KEYS =
  "The input line sends a whole line when you press Enter. In keys mode every key goes to the game as you press it, and the input line is off.";

// Key names the handlers share with the table above.
export const HELP_KEY = "?";
export const FOCUS_TILE_CODE = /^Digit[1-6]$/;
export const ZOOM_TILE_CODE = "KeyZ";
/** With Ctrl, in Play: keys mode for the focused pane (C-167). */
export const KEYS_MODE_CODE = "KeyK";

/** Focus is in a text field of its own (a settings box, the map's go box), not the Play view's
 * input line or a pane's terminal: Ctrl+K leaves it alone there. */
export function inOtherTextField(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  if (!target.matches("input, textarea, select, [contenteditable]:not([contenteditable='false'])")) return false;
  return !target.closest(".xterm") && target.getAttribute("aria-label") !== "Input line";
}
export const DEV_PANEL_CODE = "KeyD";
export const MAP_PANEL_CODE = "KeyM";
export const PARTIES_PANEL_CODE = "KeyP";
export const BLESSINGS_PANEL_CODE = "KeyB";
export const GO_CODE = "KeyG";
export const STATS_PANEL_CODE = "KeyS";
export const SETTINGS_PANEL_CODE = "KeyT";
export const ACCOUNTS_PANEL_CODE = "KeyA";
export const GEAR_CODE = "KeyE";
export const BOSS_MODE_CODE = "KeyK";
/** With Shift: Pause all (C-166); the same key as one bot's pause. */
export const PAUSE_ALL_KEY = PAUSE_KEY;
export const ZOOM_IN_KEYS = ["+", "="];
export const ZOOM_OUT_KEYS = ["-"];
export const ZOOM_RESET_KEYS = ["0"];
