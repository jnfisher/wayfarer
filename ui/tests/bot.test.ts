// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  botButtons,
  botKeyAction,
  botWidth,
  errandItems,
  linkButton,
  narrationLine,
  paneControls,
  sendPane,
  type PaneControls,
  type PaneParty,
  type PaneSegment,
  type PaneSend,
} from "../src/lib/bot";
import type { Bot, CharacterState } from "../src/proto";

// xterm needs a real canvas; these tests only look at the header and the narration line.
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
import PaneHeader from "../src/play/PaneHeader.svelte";
import type { SpellPlan } from "../src/lib/spells";

const stopped: Bot = { state: "stopped", mode: "idle", narration: "" };
const running: Bot = { state: "running", mode: "fight", narration: "Fight: large giant rat" };
const paused: Bot = { state: "paused", mode: "fight", narration: "Paused: you took over", reason: "you took over" };

const looping: Bot = {
  ...running,
  task: { loop_id: "1:2140:8:doors:0", loop_name: "Newhaven", stop: 0, stops: [], skip: [] },
};
const going: Bot = { ...running, journey: { name: "Newhaven, Arena", to: { map: 1, room: 2150 } } };
const pausedGoing: Bot = { ...going, state: "paused", narration: "Paused: asked to pause" };

describe("the bot's controls", () => {
  it("are ► when off; ║ when on; and ■ beside either with a loop or a Go to", () => {
    const actions = (b?: Bot) => botButtons(b).map((x) => `${x.action} ${x.label}`);
    expect(actions(stopped)).toEqual(["start ►"]);
    expect(actions(running)).toEqual(["pause ║"]);
    expect(actions(looping)).toEqual(["pause ║", "stop ■"]);
    expect(actions(going)).toEqual(["pause ║", "stop ■"]);
    expect(actions(pausedGoing)).toEqual(["resume ►", "stop ■"]);
    expect(actions(paused)).toEqual(["resume ►"]);
    expect(actions(undefined)).toEqual([]);
    expect([botWidth(stopped), botWidth(running), botWidth(going), botWidth(undefined)]).toEqual([6, 6, 9, 0]);
  });

  it("say what ║ does: pause the route, or turn the bot off", () => {
    expect(botButtons(going)[0].title).toMatch(/^Pause the loop or Go to/);
    expect(botButtons(running)[0].title).toMatch(/^Turn the bot off/);
  });

  it("narrate while running or paused", () => {
    expect(narrationLine(running)).toBe("Fight: large giant rat");
    expect(narrationLine(paused)).toBe("Paused: you took over");
    expect(narrationLine(stopped)).toBeNull();
    expect(narrationLine(undefined)).toBeNull();
  });

  it("F9 is ║ and ►, F10 is ■", () => {
    expect(botKeyAction("F9", running)).toBe("pause");
    expect(botKeyAction("F9", paused)).toBe("resume");
    expect(botKeyAction("F9", stopped)).toBe("start");
    expect(botKeyAction("F10", stopped)).toBe("start");
    expect(botKeyAction("F10", running)).toBe("stop");
    expect(botKeyAction("F10", going)).toBe("stop");
    expect(botKeyAction("F10", paused)).toBe("stop");
    expect(botKeyAction("F10", undefined)).toBeNull();
    expect(botKeyAction("F8", running)).toBeNull();
  });
});

describe("the tile", () => {
  const botControl = vi.fn();
  const sessionControl = vi.fn();
  const client = { sendLine: vi.fn(), sendKeys: vi.fn(), botControl, sessionControl } as never;
  const sinks = { attach: () => () => {} } as never;
  const info = { id: "a", name: "Waydeva", server: "127.0.0.1:2323", state: "realm", last_seq: 0 } as const;

  beforeEach(() => {
    botControl.mockClear();
    Object.defineProperty(document, "fonts", { value: { load: () => Promise.resolve([]) }, configurable: true });
    vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
  });
  afterEach(cleanup);

  function tile(character: CharacterState | null) {
    const props = { info, number: 1, focused: false, zoom: 0, offline: null, client, sinks, onfocus() {}, onhelp() {} };
    return render(Tile, { ...props, character }).container;
  }

  it("minimizes with its button and is hidden while minimized", async () => {
    const onminimize = vi.fn();
    const props = { info, number: 1, focused: false, zoom: 0, offline: null, client, sinks, onfocus() {}, onhelp() {}, onminimize };
    const r = render(Tile, { ...props, character: null });
    await fireEvent.click(screen.getByRole("button", { name: "Minimize Waydeva" }));
    expect(onminimize).toHaveBeenCalledOnce();
    expect(r.container.querySelector("section.tile.hidden")).toBeNull();
    await r.rerender({ ...props, character: null, hidden: true });
    expect(r.container.querySelector("section.tile.hidden")).not.toBeNull();
    expect(r.container.querySelector("section.tile")?.getAttribute("data-session")).toBe("a");
  });

  it("has an errand menu in the realm that starts an errand, and shows its progress", async () => {
    botControl.mockClear();
    tile({ bot: stopped });
    expect(screen.queryByRole("menu", { name: "Errands" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Errands" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Pick up all" }));
    expect(botControl).toHaveBeenCalledWith("a", "pick_up_all");
    expect(screen.queryByRole("menu", { name: "Errands" })).toBeNull();
    cleanup();
    const el = tile({ bot: stopped, errand: "Equip: wear padded vest" });
    expect(el.querySelector(".controls + .narration.errand")?.textContent).toBe("Equip: wear padded vest");
    await fireEvent.click(screen.getByRole("button", { name: "Errands" }));
    expect((screen.getByRole("menuitem", { name: "Equip all" }) as HTMLButtonElement).disabled).toBe(true);
    await fireEvent.click(screen.getByRole("menuitem", { name: "Cancel errand" }));
    expect(botControl).toHaveBeenLastCalledWith("a", "cancel_errand");
  });

  it("shows boss fight mode as [-] or a skull, and the click turns it over (C-100)", async () => {
    const setBossMode = vi.fn();
    const bossClient = { sendLine: vi.fn(), sendKeys: vi.fn(), botControl, setBossMode } as never;
    const props = { info, number: 1, focused: false, zoom: 0, offline: null, client: bossClient, sinks, onfocus() {}, onhelp() {} };
    const r = render(Tile, { ...props, character: { bot: running } });
    const toggle = screen.getByRole("button", { name: "Boss fight mode" });
    expect(toggle.textContent).toBe("[-]");
    expect(toggle.getAttribute("aria-pressed")).toBe("false");
    await fireEvent.click(toggle);
    expect(setBossMode).toHaveBeenLastCalledWith("a", true);
    await r.rerender({ ...props, character: { bot: { ...running, boss_mode: true } } });
    const on = screen.getByRole("button", { name: "Boss fight mode" });
    expect(on.textContent).toBe("[☠]");
    expect(on.getAttribute("aria-pressed")).toBe("true");
    await fireEvent.click(on);
    expect(setBossMode).toHaveBeenLastCalledWith("a", false);
  });

  it("shows the Combat switch lit when on, turns it over, and shows it off during a Go to that fights nothing (C-161)", async () => {
    const setCombat = vi.fn();
    const combatClient = { sendLine: vi.fn(), sendKeys: vi.fn(), botControl, setCombat } as never;
    const props = { info, number: 1, focused: false, zoom: 0, offline: null, client: combatClient, sinks, onfocus() {}, onhelp() {} };
    const r = render(Tile, { ...props, character: { bot: running } });
    const on = screen.getByRole("button", { name: "Combat" });
    expect(on.textContent).toBe("[⚔]");
    expect(on.getAttribute("aria-pressed")).toBe("true");
    await fireEvent.click(on);
    expect(setCombat).toHaveBeenLastCalledWith("a", false);
    await r.rerender({ ...props, character: { bot: { ...running, combat_off: true } } });
    const off = screen.getByRole("button", { name: "Combat" });
    expect(off.getAttribute("aria-pressed")).toBe("false");
    expect(off.title).toMatch(/^Combat is off: it attacks nothing/);
    await fireEvent.click(off);
    expect(setCombat).toHaveBeenLastCalledWith("a", true);
    const passive = { name: "Newhaven, Arena", to: { map: 1, room: 2150 }, passive: true };
    await r.rerender({ ...props, character: { bot: { ...running, combat_off: true, journey: passive } } });
    const held = screen.getByRole("button", { name: "Combat" });
    expect(held.getAttribute("aria-pressed")).toBe("false");
    expect(held.title).toMatch(/^Combat is off for this Go to/);
    await fireEvent.click(held);
    expect(setCombat).toHaveBeenLastCalledWith("a", true);
  });

  it("shows the flee switch lit when on, turns it over, and holds it off in boss fight mode (C-143)", async () => {
    const setFlee = vi.fn();
    const fleeClient = { sendLine: vi.fn(), sendKeys: vi.fn(), botControl, setFlee } as never;
    const props = { info, number: 1, focused: false, zoom: 0, offline: null, client: fleeClient, sinks, onfocus() {}, onhelp() {} };
    const r = render(Tile, { ...props, character: { bot: running } });
    const off = screen.getByRole("button", { name: "Fleeing" });
    expect(off.getAttribute("aria-pressed")).toBe("false");
    await fireEvent.click(off);
    expect(setFlee).toHaveBeenLastCalledWith("a", true);
    await r.rerender({ ...props, character: { bot: { ...running, flee_on: true } } });
    const on = screen.getByRole("button", { name: "Fleeing" });
    expect(on.getAttribute("aria-pressed")).toBe("true");
    await fireEvent.click(on);
    expect(setFlee).toHaveBeenLastCalledWith("a", false);
    await r.rerender({ ...props, character: { bot: { ...running, flee_on: true, boss_mode: true } } });
    const boss = screen.getByRole("button", { name: "Fleeing" }) as HTMLButtonElement;
    expect(boss.getAttribute("aria-pressed")).toBe("false");
    expect(boss.disabled).toBe(true);
  });

  it("sends a sysop goto from the errand menu's towns (C-080)", async () => {
    const sysGoto = vi.fn();
    const gotoClient = { sendLine: vi.fn(), sendKeys: vi.fn(), botControl, sysGoto } as never;
    const props = { info, number: 1, focused: false, zoom: 0, offline: null, client: gotoClient, sinks, onfocus() {}, onhelp() {} };
    render(Tile, { ...props, character: { bot: running } });
    await fireEvent.click(screen.getByRole("button", { name: "Errands" }));
    expect(screen.queryByRole("menuitem", { name: "Rhudaur" })).toBeNull();
    await fireEvent.click(screen.getByRole("menuitem", { name: "Sysop goto ▸" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Rhudaur" }));
    expect(sysGoto).toHaveBeenCalledWith("a", "rhudaur");
    expect(screen.queryByRole("menu", { name: "Errands" })).toBeNull();
  });

  it("offers the errands with the bot stopped or running (C-079), and the spell plan always", () => {
    expect(errandItems(stopped, undefined).map((i) => [i.label, i.disabled])).toEqual([
      ["Pick up all", false],
      ["Equip all", false],
      ["Train", false],
      ["Recover death pile", true],
      ["Spell plan…", false],
    ]);
    // Running: they go too; the loop or Go to stops and the bot keeps running.
    const beside = errandItems(running, undefined);
    expect(beside.map((i) => i.disabled)).toEqual([false, false, false, true, false]);
    expect(beside[0].title).toContain("keeps running");
    expect(errandItems(paused, "Pick up: get torch").map((i) => i.label)).toEqual([
      "Pick up all",
      "Equip all",
      "Train",
      "Recover death pile",
      "Spell plan…",
      "Cancel errand",
    ]);
    // Recovering the pile needs a death on record.
    const died = [{ at: "2026-10-22T12:00:00Z", kind: "death", map: 1, room: 1217, name: "Slum Street" }];
    expect(errandItems(stopped, undefined, died).find((i) => i.action === "recover_pile")?.disabled).toBe(false);
  });

  it("shows the spell plan the brain sends after Spell plan… is picked", async () => {
    const requestSpellPlan = vi.fn();
    const planClient = { sendLine: vi.fn(), sendKeys: vi.fn(), botControl, requestSpellPlan } as never;
    const props = { info, number: 1, focused: false, zoom: 0, offline: null, client: planClient, sinks, onfocus() {}, onhelp() {} };
    const r = render(Tile, { ...props, character: { bot: stopped } });
    await fireEvent.click(screen.getByRole("button", { name: "Errands" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Spell plan…" }));
    expect(requestSpellPlan).toHaveBeenCalledWith("a");
    expect(screen.getByText("Asking the brain…")).toBeTruthy();
    const plan: SpellPlan = {
      type: "spell_plan",
      session: "a",
      cash: 500,
      items: [
        { spell: "illuminate", spell_level: 2, scroll: "scroll of illuminate", shop: "Newhaven Spell Shop", map: 1, room: 2144, price: 400, steps: 12, usable: true, affordable: true },
        { spell: "mend", spell_level: 3, scroll: "scroll of mend", shop: "Newhaven Spell Shop", map: 1, room: 2144, price: 800, steps: 12, usable: true, affordable: false },
        { spell: "firebolt", spell_level: 9, scroll: "scroll of firebolt", shop: "Mage Spell Shop", map: 1, room: 2200, price: 5000, usable: false, affordable: false },
      ],
    };
    await r.rerender({ ...props, character: { bot: stopped }, plan });
    const rows = [...document.querySelectorAll(".plan li")].map((li) => li.textContent);
    expect(rows).toEqual([
      "✓ illuminate: 4 gold, Newhaven Spell Shop, 12 steps",
      "  mend: 8 gold, Newhaven Spell Shop, 12 steps",
      "  firebolt (needs level 9): 50 gold, Mage Spell Shop, no way there",
    ]);
    expect(document.querySelector(".plan .totals")?.textContent).toBe(
      "With 5 gold on hand: 1 of 2 usable now (4 gold); all 2 cost 12 gold",
    );
    // Buying goes through the errand; Spell plan itself only shows.
    await fireEvent.click(screen.getByRole("button", { name: "buy spells" }));
    expect(botControl).toHaveBeenLastCalledWith("a", "buy_spells");
    await fireEvent.click(screen.getByRole("button", { name: "Close the spell plan" }));
    expect(screen.queryByRole("region", { name: "Spell plan" })).toBeNull();
  });

  it("has a log off button in the realm, and a connect button once closed or lost", async () => {
    sessionControl.mockClear();
    tile({ bot: stopped });
    await fireEvent.click(screen.getByRole("button", { name: "[log off]" }));
    expect(sessionControl).toHaveBeenCalledWith("a", "log_off");
    cleanup();
    for (const state of ["closed", "lost"] as const) {
      render(Tile, { info: { ...info, state }, number: 1, focused: false, zoom: 0, offline: null, client, sinks, onfocus() {}, onhelp() {}, character: null });
      await fireEvent.click(screen.getByRole("button", { name: "[connect]" }));
      cleanup();
    }
    expect(sessionControl.mock.calls).toEqual([["a", "log_off"], ["a", "connect"], ["a", "connect"]]);
    expect(linkButton("connecting")).toBeNull();
  });

  it("offers to connect and recover in Silvermere from the connect button's menu (C-093)", async () => {
    const recoverTo = vi.fn();
    const recoverClient = { sendLine: vi.fn(), sendKeys: vi.fn(), botControl, sessionControl, recoverTo } as never;
    render(Tile, { info: { ...info, state: "lost" }, number: 1, focused: false, zoom: 0, offline: null, client: recoverClient, sinks, onfocus() {}, onhelp() {}, character: null });
    expect(screen.queryByRole("menu", { name: "Connect options" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Connect options" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Connect and recover in Silvermere" }));
    expect(recoverTo).toHaveBeenCalledWith("a", "silvermere");
    expect(screen.queryByRole("menu", { name: "Connect options" })).toBeNull();
    cleanup();
    // In the realm there is log off, and no connect menu.
    tile({ bot: stopped });
    expect(screen.queryByRole("button", { name: "Connect options" })).toBeNull();
  });

  it("has a start button and no narration while stopped", async () => {
    const el = tile({ bot: stopped });
    expect(el.querySelector(".narration")).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "start the bot" }));
    expect(botControl).toHaveBeenCalledWith("a", "start");
  });

  it("shows the narration under the header while running, with pause and stop", async () => {
    const el = tile({ bot: going });
    expect(el.querySelector(".controls + .narration")?.textContent).toBe("Fight: large giant rat");
    expect([...el.querySelectorAll(".controls .ctl:not(.link):not([aria-label=Errands]):not(.boss):not(.flee):not(.combat)")].map((b) => b.textContent)).toEqual(["[║]", "[■]"]);
    await fireEvent.click(screen.getByRole("button", { name: "pause the bot" }));
    await fireEvent.click(screen.getByRole("button", { name: "stop the bot" }));
    expect(botControl.mock.calls).toEqual([
      ["a", "pause"],
      ["a", "stop"],
    ]);
  });

  it("resumes when paused", async () => {
    const el = tile({ bot: paused });
    expect(el.querySelector(".narration.paused")?.textContent).toBe("Paused: you took over");
    await fireEvent.click(screen.getByRole("button", { name: "resume the bot" }));
    expect(botControl).toHaveBeenCalledWith("a", "resume");
  });

  it("has no controls without a bot (no world pack, or no brain)", () => {
    for (const character of [{}, null]) {
      const el = tile(character);
      expect(el.querySelector(".controls .ctl:not(.link):not([aria-label=Errands]):not(.boss):not(.flee):not(.combat)")).toBeNull();
      cleanup();
    }
  });
});

// The pane's controls (C-168): every state of docs/plan/ui-mockups/controls.png, and what each
// click sends from each.
describe("the pane's controls", () => {
  const alone: PaneParty = { session: "a", sessions: ["a"], follower: false };
  const leader: PaneParty = { session: "a", sessions: ["a", "b"], follower: false };
  const follower: PaneParty = { session: "b", sessions: ["a", "b"], follower: true };
  const realm = { state: "realm", server: "127.0.0.1:2323", brain: true };
  const barracks: Bot = {
    ...running,
    narration: "Loop Orc Barracks: to stop 53/104 Barracks, Mess Hall",
    flee_on: true,
    task: { loop_id: "x", loop_name: "Orc Barracks", stop: 52, stops: Array(104).fill({ map: 1, room: 1 }), skip: [] },
  };
  const ctl = (action: string, session = "a"): PaneSend => ({ msg: "bot_control", session, action }) as PaneSend;
  const boss = (on: boolean, ...sessions: string[]): PaneSend[] => sessions.map((session) => ({ msg: "set_boss_mode", session, on }));

  function bot(c: PaneControls) {
    if (c.kind !== "bot") throw new Error(`not the bot's row: ${c.kind}`);
    return c;
  }
  const seg = (c: PaneControls, state: string): PaneSegment => bot(c).segments.find((g) => g.state === state)!;
  /** The row's segments as words, the lit one in brackets and a kept one starred. */
  const words = (c: PaneControls) =>
    bot(c)
      .segments.map((g) => (g.lit ? `[${g.label}]` : g.kept ? `${g.label}*` : g.label))
      .join(" ");

  it("try it: looping, the route named with its stop; ✕ drops it and the bot stays on", () => {
    const c = paneControls(barracks, alone, realm, true);
    expect(words(c)).toBe("Off Stay [⟳ Orc Barracks 53/104] Boss");
    expect(bot(c).segments.filter((g) => g.lit)).toHaveLength(1);
    expect(seg(c, "route").sends).toEqual([]);
    expect(seg(c, "route").drop?.sends).toEqual([ctl("stop")]);
    expect(seg(c, "off").sends).toEqual([ctl("pause")]);
    expect(seg(c, "stay").sends).toEqual([ctl("stop")]);
    expect(seg(c, "boss").sends).toEqual(boss(true, "a"));
    expect(bot(c).combat).toMatchObject({ on: true, locked: false, sends: [{ msg: "set_combat", session: "a", on: false }] });
    expect(bot(c).flee).toMatchObject({ on: true, locked: false, sends: [{ msg: "set_flee", session: "a", on: false }] });
    expect(bot(c).narration).toMatchObject({ text: "Loop Orc Barracks: to stop 53/104 Barracks, Mess Hall", tone: "route" });
  });

  it("off: it sends nothing; Stay starts it, Route… opens the map, Boss turns boss fight mode on", () => {
    const c = paneControls(stopped, alone, realm, true);
    expect(words(c)).toBe("[Off] Stay Route… Boss");
    expect(seg(c, "off").sends).toEqual([]);
    expect(seg(c, "stay").sends).toEqual([ctl("start")]);
    expect(seg(c, "route").sends).toEqual([{ msg: "open_route" }]);
    expect(seg(c, "route").drop).toBeUndefined();
    expect(seg(c, "boss").sends).toEqual(boss(true, "a"));
    expect(bot(c).flee.on).toBe(false);
    expect(bot(c).narration).toMatchObject({ text: "Bot off. It sends nothing: you play", tone: "off" });
    // Paused with no route is Off too; Stay goes on.
    const p = paneControls(paused, alone, realm, true);
    expect(words(p)).toBe("[Off] Stay Route… Boss");
    expect(seg(p, "stay").sends).toEqual([ctl("resume")]);
    expect(bot(p).narration).toMatchObject({ text: "Paused: you took over", title: "you took over", tone: "paused" });
  });

  it("stay: on with no route; Off pauses it", () => {
    const c = paneControls(running, alone, realm, true);
    expect(words(c)).toBe("Off [Stay] Route… Boss");
    expect(seg(c, "stay").sends).toEqual([]);
    expect(seg(c, "off").sends).toEqual([ctl("pause")]);
    expect(seg(c, "route").sends).toEqual([{ msg: "open_route" }]);
    expect(bot(c).narration.tone).toBe("stay");
  });

  it("going with Combat off: the Go to by name, the switch off and why", () => {
    const c = paneControls(
      { ...going, combat_off: true, flee_on: true, journey: { ...going.journey!, passive: true } },
      alone,
      realm,
      true,
    );
    expect(words(c)).toBe("Off Stay [→ Newhaven, Arena] Boss");
    expect(bot(c).combat.on).toBe(false);
    expect(bot(c).combat.title).toMatch(/off for this Go to/);
    expect(bot(c).combat.sends).toEqual([{ msg: "set_combat", session: "a", on: true }]);
    expect(seg(c, "route").drop?.sends).toEqual([ctl("stop")]);
  });

  it("off with a route kept: shown paused; clicking it goes on, ✕ drops it, Stay drops it and stays on", () => {
    const c = paneControls({ ...barracks, state: "paused", narration: "Paused: asked to pause" }, alone, realm, true);
    expect(words(c)).toBe("[Off] Stay ⟳ Orc Barracks · paused* Boss");
    expect(seg(c, "route").sends).toEqual([ctl("resume")]);
    expect(seg(c, "route").drop?.sends).toEqual([ctl("stop")]);
    expect(seg(c, "route").drop?.title).toMatch(/stays off/);
    expect(seg(c, "stay").sends).toEqual([ctl("stop"), ctl("start")]);
    expect(seg(c, "off").sends).toEqual([]);
    expect(bot(c).narration.tone).toBe("paused");
    const g = paneControls(pausedGoing, alone, realm, true);
    expect(words(g)).toBe("[Off] Stay → Newhaven, Arena · paused* Boss");
  });

  it("boss: the whole party, Shift for this one; other states turn it off the same way; Flee when low locked", () => {
    const b: Bot = { ...running, boss_mode: true, flee_on: true };
    const c = paneControls(b, leader, realm, true);
    expect(words(c)).toBe("Off Stay Route… [Boss]");
    expect(seg(c, "boss").sends).toEqual([]);
    expect(seg(c, "stay").sends).toEqual(boss(false, "a", "b"));
    expect(seg(c, "stay").shiftSends).toEqual(boss(false, "a"));
    expect(seg(c, "off").sends).toEqual([...boss(false, "a", "b"), ctl("pause")]);
    expect(seg(c, "off").shiftSends).toEqual([...boss(false, "a"), ctl("pause")]);
    expect(seg(c, "route").sends).toEqual([...boss(false, "a", "b"), { msg: "open_route" }]);
    expect(bot(c).flee).toMatchObject({ on: false, locked: true, sends: [] });
    expect(bot(c).flee.title).toMatch(/never in boss fight mode/);
    expect(seg(c, "boss").title).toMatch(/Shift\+click/);
    expect(bot(c).narration.tone).toBe("boss");
    // Turning it on: the party, or Shift for one.
    const s = paneControls(running, leader, realm, true);
    expect(seg(s, "boss").sends).toEqual(boss(true, "a", "b"));
    expect(seg(s, "boss").shiftSends).toEqual(boss(true, "a"));
    // Paused in boss fight mode: Off lit, Boss kept; clicking it goes on.
    const p = paneControls({ ...b, state: "paused" }, leader, realm, true);
    expect(words(p)).toBe("[Off] Stay Route… Boss*");
    expect(seg(p, "boss").sends).toEqual([ctl("resume")]);
    expect(seg(p, "stay").sends).toEqual([...boss(false, "a", "b"), ctl("resume")]);
    expect(bot(p).flee.locked).toBe(true);
    // Stopped in boss fight mode (how the brain leaves a pause with no route): Boss starts it.
    const st = paneControls({ ...b, state: "stopped" }, leader, realm, true);
    expect(words(st)).toBe("[Off] Stay Route… Boss*");
    expect(seg(st, "boss").sends).toEqual([ctl("start")]);
  });

  it("an errand: on the narration line with Cancel errand, and in the menu", () => {
    const c = paneControls(running, alone, realm, true, { errand: "Errand: walking to the trainer in Silvermere" });
    expect(words(c)).toBe("Off [Stay] Route… Boss");
    expect(bot(c).narration).toMatchObject({ text: "Errand: walking to the trainer in Silvermere", tone: "errand" });
    expect(bot(c).errand?.cancel).toEqual([ctl("cancel_errand")]);
    const items = bot(c).menu.filter((m) => m.kind === "errand");
    expect(items.map((m) => `${m.label}${m.disabled ? " (grey)" : ""}`)).toEqual([
      "Pick up all (grey)",
      "Equip all (grey)",
      "Train (grey)",
      "Recover death pile (grey)",
      "Cancel errand",
    ]);
    expect(items.at(-1)?.sends).toEqual([ctl("cancel_errand")]);
    expect(bot(paneControls(running, alone, realm, true)).errand).toBeNull();
  });

  it("the ⋯ menu: the server, the errands, Sysop goto with its towns, Log off, Settings…, Show alone, Minimise, Help", () => {
    const c = paneControls(stopped, leader, realm, true, { places: [{ kind: "death", map: 1, room: 2, name: "x" } as never] });
    expect(c.menu.map((m) => `${m.label}${m.disabled ? " (grey)" : ""}`)).toEqual([
      "on 127.0.0.1:2323 (grey)",
      "Pick up all",
      "Equip all",
      "Train",
      "Recover death pile",
      "Spell plan…",
      "Cancel errand (grey)",
      "Sysop goto",
      "Log off",
      "Settings…",
      "Show alone",
      "Minimise",
      "Help",
    ]);
    const byLabel = (l: string) => c.menu.find((m) => m.label === l)!;
    expect(byLabel("Pick up all").sends).toEqual([ctl("pick_up_all")]);
    expect(byLabel("Train").sends).toEqual([ctl("train")]);
    expect(byLabel("Recover death pile").sends).toEqual([ctl("recover_pile")]);
    expect(byLabel("Spell plan…").kind).toBe("spell_plan");
    expect(byLabel("Log off").sends).toEqual([{ msg: "session_control", session: "a", action: "log_off" }]);
    const sysop = byLabel("Sysop goto");
    expect(sysop.title).toMatch(/whole party/);
    expect(sysop.towns?.map((t) => t.label)).toEqual(["Newhaven", "Silvermere", "Rhudaur", "Khazarad", "Lost City"]);
    expect(sysop.towns?.[1].sends).toEqual([{ msg: "sys_goto", session: "a", town: "silvermere" }]);
    // No death on record: greyed, as today. Not a sysop: no Sysop goto.
    const plain = paneControls(stopped, alone, realm, false);
    expect(plain.menu.find((m) => m.label === "Recover death pile")?.disabled).toBe(true);
    expect(plain.menu.some((m) => m.kind === "sysop")).toBe(false);
    expect(paneControls(stopped, alone, realm, true, { alone: true }).menu.some((m) => m.label === "Back to every pane")).toBe(true);
  });

  it("not in the realm: the badge and Connect, with recover in Silvermere on its arrow; the controls return in the realm", () => {
    const lost = { ...realm, state: "lost" };
    const c = paneControls(barracks, alone, lost, true);
    expect(c.kind).toBe("connection");
    if (c.kind !== "connection") return;
    expect(c.badge).toBe("lost");
    expect(c.link?.action).toBe("connect");
    expect(c.link?.sends).toEqual([{ msg: "session_control", session: "a", action: "connect" }]);
    expect(c.recover).toMatchObject({ label: "Connect and recover in Silvermere", sends: [{ msg: "recover_to", session: "a", town: "silvermere" }] });
    expect(c.menu.map((m) => m.label)).toEqual(["on 127.0.0.1:2323", "Settings…", "Show alone", "Minimise", "Help"]);
    // At the menu: Log off on the row and in ⋯, no recover.
    const menu = paneControls(barracks, alone, { ...realm, state: "menu" }, true);
    expect(menu.kind === "connection" && menu.link?.action).toBe("log_off");
    expect(menu.kind === "connection" && menu.recover).toBeNull();
    expect(menu.menu.some((m) => m.kind === "log_off")).toBe(true);
    // Connecting: the badge alone.
    const connecting = paneControls(barracks, alone, { ...realm, state: "connecting" }, true);
    expect(connecting.kind === "connection" && connecting.link).toBeNull();
    // Back in the realm: as they were.
    expect(words(paneControls(barracks, alone, realm, true))).toBe("Off Stay [⟳ Orc Barracks 53/104] Boss");
    // No brain, or no bot yet.
    expect(paneControls(undefined, alone, { ...realm, brain: false }, true)).toMatchObject({ kind: "none", text: "no brain" });
    expect(paneControls(undefined, alone, realm, true)).toMatchObject({ kind: "none", text: "no bot" });
  });

  it("a follower: Stay reads Follow; Boss is the party's; walking errands say it leaves first", () => {
    const c = paneControls(running, follower, realm, true, { following: "Asa" });
    expect(words(c)).toBe("Off [Follow] Route… Boss");
    expect(seg(c, "boss").sends).toEqual(boss(true, "a", "b"));
    expect(seg(c, "boss").shiftSends).toEqual(boss(true, "b"));
    expect(seg(c, "off").sends).toEqual([ctl("pause", "b")]);
    expect(c.menu.find((m) => m.label === "Train")?.title).toMatch(/^Leaves Asa's party first/);
    expect(c.menu.find((m) => m.label === "Pick up all")?.title).not.toMatch(/Leaves/);
    const off = paneControls(stopped, follower, realm, true, { following: "Asa" });
    expect(seg(off, "stay").sends).toEqual([ctl("start", "b")]);
  });

  it("sends a click's messages in order through the client", () => {
    const calls: string[] = [];
    const rec =
      (name: string) =>
      (...args: unknown[]) => {
        calls.push(`${name} ${args.join(" ")}`);
        return true;
      };
    const client = {
      botControl: rec("bot_control"),
      setBossMode: rec("set_boss_mode"),
      setFlee: rec("set_flee"),
      setCombat: rec("set_combat"),
      sessionControl: rec("session_control"),
      recoverTo: rec("recover_to"),
      sysGoto: rec("sys_goto"),
    };
    const open = vi.fn();
    sendPane(
      client,
      [
        ...boss(false, "a", "b"),
        ctl("pause"),
        { msg: "set_flee", session: "a", on: true },
        { msg: "set_combat", session: "a", on: false },
        { msg: "session_control", session: "a", action: "connect" },
        { msg: "recover_to", session: "a", town: "silvermere" },
        { msg: "sys_goto", session: "a", town: "rhudaur" },
        { msg: "open_route" },
      ],
      open,
    );
    expect(calls).toEqual([
      "set_boss_mode a false",
      "set_boss_mode b false",
      "bot_control a pause",
      "set_flee a true",
      "set_combat a false",
      "session_control a connect",
      "recover_to a silvermere",
      "sys_goto a rhudaur",
    ]);
    expect(open).toHaveBeenCalledOnce();
  });
});

describe("the pane's header", () => {
  const info = { id: "a", name: "Kasimir", server: "127.0.0.1:2323", state: "realm", last_seq: 0 } as const;
  let client: Record<string, ReturnType<typeof vi.fn>>;
  afterEach(cleanup);

  function header(character: CharacterState | null, extra: Record<string, unknown> = {}) {
    client = {
      botControl: vi.fn(),
      setBossMode: vi.fn(),
      setFlee: vi.fn(),
      setCombat: vi.fn(),
      sessionControl: vi.fn(),
      recoverTo: vi.fn(),
      sysGoto: vi.fn(),
      requestSpellPlan: vi.fn(),
    };
    const handlers = {
      onkeys: vi.fn(),
      onmap: vi.fn(),
      onalone: vi.fn(),
      onhide: vi.fn(),
      onhelp: vi.fn(),
      onroute: vi.fn(),
      onsettings: vi.fn(),
    };
    const r = render(PaneHeader, {
      info,
      number: 1,
      character,
      client: client as never,
      parties: [],
      names: {},
      keys: false,
      alone: false,
      view: "terminal",
      paused: null,
      onview: vi.fn(),
      ...handlers,
      ...extra,
    });
    return { ...r, ...handlers };
  }

  it("draws the one control with one lit, and a click sends what paneControls says", async () => {
    const h = header({ bot: { ...running, task: { loop_id: "x", loop_name: "Orc Barracks", stop: 0, stops: [{ map: 1, room: 1 }], skip: [] } } });
    const lit = [...h.container.querySelectorAll(".segment.lit")];
    expect(lit.map((e) => e.textContent?.trim())).toEqual(["⟳ Orc Barracks 1/1✕"]);
    await fireEvent.click(screen.getByRole("button", { name: "Drop the route" }));
    expect(client.botControl).toHaveBeenCalledWith("a", "stop");
    await fireEvent.click(screen.getByRole("button", { name: "Off" }));
    expect(client.botControl).toHaveBeenLastCalledWith("a", "pause");
    await fireEvent.click(screen.getByRole("button", { name: "Boss" }), { shiftKey: true });
    expect(client.setBossMode).toHaveBeenCalledWith("a", true);
    await fireEvent.click(screen.getByRole("button", { name: "Combat" }));
    expect(client.setCombat).toHaveBeenCalledWith("a", false);
    await fireEvent.click(screen.getByRole("button", { name: "Flee when low" }));
    expect(client.setFlee).toHaveBeenCalledWith("a", true);
  });

  it("puts the rules badge after class and level, and the total exp in exp/h's hover (C-176)", () => {
    const h = header({ class: "Warrior", level: 3, exp: 1230, exp_percent: 45, rule_set: { rules: "1.20", probes: 1, help: [] } });
    expect(h.container.querySelector(".rules")?.textContent).toBe("1.20");
    expect(h.container.querySelector(".exp")?.getAttribute("title")).toBe("Exp per hour for this run · total exp 1,230 (45%)");
    cleanup();
    const plain = header({ class: "Warrior", level: 3 });
    expect(plain.container.querySelector(".rules")).toBeNull();
  });

  it("Route… opens the map; Flee when low is locked in Boss", async () => {
    const h = header({ bot: { ...running, boss_mode: true } });
    expect((screen.getByRole("button", { name: "Flee when low" }) as HTMLButtonElement).disabled).toBe(true);
    await fireEvent.click(screen.getByRole("button", { name: "Route" }));
    expect(client.setBossMode).toHaveBeenCalledWith("a", false);
    expect(h.onroute).toHaveBeenCalledOnce();
  });

  it("shows an errand with Cancel errand on the narration line", async () => {
    const h = header({ bot: running, errand: "Errand: walking to the trainer" });
    expect(h.container.querySelector(".narration.errand")?.textContent).toBe("Errand: walking to the trainer");
    await fireEvent.click(screen.getByRole("button", { name: "Cancel errand" }));
    expect(client.botControl).toHaveBeenCalledWith("a", "cancel_errand");
  });

  it("has the ⋯ menu: errands, sysop goto's towns, log off, settings, minimise and help", async () => {
    const h = header({ bot: stopped });
    await fireEvent.click(screen.getByRole("button", { name: "More" }));
    expect(screen.getByText("on 127.0.0.1:2323")).toBeTruthy();
    await fireEvent.click(screen.getByRole("menuitem", { name: "Equip all" }));
    expect(client.botControl).toHaveBeenCalledWith("a", "equip_all");
    expect(screen.queryByRole("menu", { name: "More" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "More" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: /Sysop goto/ }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Khazarad" }));
    expect(client.sysGoto).toHaveBeenCalledWith("a", "khazarad");
    await fireEvent.click(screen.getByRole("button", { name: "More" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Log off" }));
    expect(client.sessionControl).toHaveBeenCalledWith("a", "log_off");
    await fireEvent.click(screen.getByRole("button", { name: "More" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Minimise" }));
    expect(h.onhide).toHaveBeenCalledOnce();
    await fireEvent.click(screen.getByRole("button", { name: "More" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: /Spell plan/ }));
    expect(client.requestSpellPlan).toHaveBeenCalledWith("a");
     // Settings…: the settings view on this character (C-174).
    await fireEvent.click(screen.getByRole("button", { name: "More" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: /Settings…/ }));
    expect(h.onsettings).toHaveBeenCalledOnce();
  });

  it("gives way to the badge and Connect out of the realm", async () => {
    header({ bot: running }, { info: { ...info, state: "lost" } });
    expect(screen.queryByRole("button", { name: "Off" })).toBeNull();
    expect(screen.getByText("lost")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    expect(client.sessionControl).toHaveBeenCalledWith("a", "connect");
    await fireEvent.click(screen.getByRole("button", { name: "Connect options" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Connect and recover in Silvermere" }));
    expect(client.recoverTo).toHaveBeenCalledWith("a", "silvermere");
  });
});
