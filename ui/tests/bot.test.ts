// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  botKeyAction,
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

import PaneHeader from "../src/play/PaneHeader.svelte";

const stopped: Bot = { state: "stopped", mode: "idle", narration: "" };
const running: Bot = { state: "running", mode: "fight", narration: "Fight: large giant rat" };
const paused: Bot = { state: "paused", mode: "fight", narration: "Paused: you took over", reason: "you took over" };

const going: Bot = { ...running, journey: { name: "Newhaven, Arena", to: { map: 1, room: 2150 } } };
const pausedGoing: Bot = { ...going, state: "paused", narration: "Paused: asked to pause" };

describe("the bot's keys and narration", () => {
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
