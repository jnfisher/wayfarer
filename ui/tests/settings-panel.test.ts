// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import SettingsPanel from "../src/SettingsPanel.svelte";
import { groupRows, numberChange, resetChange, show, sourceLabel, type SettingsMessage } from "../src/lib/settings";
import type { SettingRow } from "../src/proto";

const session = { id: "a", name: "Aria", server: "silvermere", state: "realm", last_seq: 0 } as never;

const flee: SettingRow = {
  key: "health.flee_below_hp",
  label: "Flee below",
  help: "Leave the fight and run when HP falls below this.",
  group: "health",
  section: "staying_alive",
  tier: "essential",
  kind: { kind: "int", min: 0, max: 90 },
  unit: "%",
  default: 25,
  value: 35,
  source: "character",
  own: 35,
  megamud: "HP Run If Below",
};
const heal: SettingRow = {
  key: "spells.heal",
  label: "Healing spells",
  help: "Auto or off.",
  group: "spells",
  section: "healing",
  tier: "essential",
  kind: { kind: "choice", options: ["auto", "off"] },
  unit: "",
  default: "auto",
  value: "auto",
  source: "default",
};
const gold: SettingRow = {
  key: "cash.gold",
  label: "Pick up gold",
  help: "Gold crowns.",
  group: "cash",
  section: "coins",
  tier: "essential",
  kind: { kind: "bool" },
  unit: "",
  default: false,
  value: false,
  source: "default",
};
const leg: SettingRow = {
  key: "bot.leg_tries",
  label: "Tries to reach a stop",
  help: "Walks.",
  group: "bot",
  section: "travel",
  tier: "advanced",
  kind: { kind: "int", min: 1, max: 10 },
  unit: "tries",
  default: 3,
  value: 3,
  source: "default",
};

const settings: SettingsMessage = {
  type: "settings",
  session: "a",
  layer: "character",
  files: [{ layer: "character", path: "/data/characters/a.toml", exists: true }],
  rows: [flee, heal, gold, leg],
};

describe("the settings rows", () => {
  it("are grouped in the forms' order, advanced ones only on request", () => {
    expect(groupRows(settings.rows, false).map((g) => g.id)).toEqual(["health", "spells", "cash"]);
    expect(groupRows(settings.rows, true).map((g) => g.id)).toEqual(["health", "spells", "cash", "bot"]);
  });

  it("check a number against the range before it is sent", () => {
    expect(numberChange(flee, "40")).toEqual({ key: "health.flee_below_hp", value: 40 });
    expect(numberChange(flee, " 40 ")).toEqual({ key: "health.flee_below_hp", value: 40 });
    for (const bad of ["", "abc", "4.5", "91", "-1"]) expect(numberChange(flee, bad)).toBeUndefined();
    expect(numberChange(heal, "1")).toBeUndefined();
  });

  it("say what they hold and where it comes from", () => {
    expect([show(35), show(true), show(false), show("auto")]).toEqual(["35", "on", "off", "auto"]);
    expect(sourceLabel("preset")).toBe("class & style");
    expect(resetChange(flee)).toEqual({ key: "health.flee_below_hp" });
  });
});

describe("the settings tab", () => {
  afterEach(cleanup);

  const render_ = (extra: Record<string, unknown> = {}) =>
    render(SettingsPanel, {
      session,
      settings,
      attached: true,
      onrequest: () => {},
      onsave: () => {},
      ...extra,
    });

  it("shows each setting with its value, its source and the file", () => {
    const { container } = render_();
    const row = (k: string) => container.querySelector(`[data-key="${k}"]`)!;
    expect((row("health.flee_below_hp").querySelector("input") as HTMLInputElement).value).toBe("35");
    expect(row("health.flee_below_hp").textContent).toContain("set here");
    expect(row("spells.heal").textContent).toContain("default");
    expect(container.textContent).toContain("/data/characters/a.toml");
    // "all" is on by default: the advanced setting shows.
    expect(container.querySelector('[data-key="bot.leg_tries"]')).not.toBeNull();
  });

  it("ends with the monster rules, folded away, for the focused character", async () => {
    const onrule = vi.fn();
    const { container } = render_({
      rules: [{ pattern: "giant roc", rule: "ignore", source: "default" }],
      onrule,
    });
    const details = container.querySelector(".list > details.monster-rules") as HTMLDetailsElement;
    expect(details.parentElement!.lastElementChild).toBe(details);
    expect(details.open).toBe(false);
    expect(details.querySelector("summary")!.textContent).toBe("monster rules (1)");
    await fireEvent.click(screen.getByRole("button", { name: "remove giant roc" }));
    expect(onrule).toHaveBeenLastCalledWith("a", "giant roc", null);
  });

  it("shows the attack spell to choose under 'Attack spells', and sends the choice", async () => {
    const attack: SettingRow = { ...heal, key: "spells.attack", label: "Attack spells" };
    const onattackspell = vi.fn();
    const spells = [
      { short: "blaz", name: "blaze", mana: 12 },
      { short: "isto", name: "ice storm", mana: 20 },
    ];
    const { container } = render_({
      settings: { ...settings, rows: [flee, attack, heal] },
      attackSpells: spells,
      onattackspell,
    });
    const row = container.querySelector('[data-key="attack_spell"]')!;
    // Right after the Attack spells row.
    expect(row.previousElementSibling!.getAttribute("data-key")).toBe("spells.attack");
    const select = row.querySelector("select") as HTMLSelectElement;
    expect(select.value).toBe("");
    expect([...select.options].map((o) => o.textContent)).toEqual([
      "auto (the strongest it can pay for)",
      "blaze (blaz, 12 mana)",
      "ice storm (isto, 20 mana)",
    ]);
    await fireEvent.change(select, { target: { value: "isto" } });
    expect(onattackspell).toHaveBeenLastCalledWith("a", "isto");
    await fireEvent.change(select, { target: { value: "" } });
    expect(onattackspell).toHaveBeenLastCalledWith("a", null);
  });

  it("shows the area spell to choose under 'Area spells', and sends the choice", async () => {
    const area: SettingRow = { ...heal, key: "spells.area", label: "Area spells" };
    const onareaspell = vi.fn();
    const { container } = render_({
      settings: { ...settings, rows: [flee, area, heal] },
      areaSpells: [
        { short: "blad", name: "dancing blades", mana: 26 },
        { short: "fbal", name: "fireball", mana: 34 },
      ],
      areaSpell: "blad",
      onareaspell,
    });
    const row = container.querySelector('[data-key="area_spell"]')!;
    expect(row.previousElementSibling!.getAttribute("data-key")).toBe("spells.area");
    const select = row.querySelector("select") as HTMLSelectElement;
    expect(select.value).toBe("blad");
    await fireEvent.change(select, { target: { value: "fbal" } });
    expect(onareaspell).toHaveBeenLastCalledWith("a", "fbal");
    await fireEvent.change(select, { target: { value: "" } });
    expect(onareaspell).toHaveBeenLastCalledWith("a", null);
  });

  it("lists the items to collect under 'Carry coins up to', and sends the whole list", async () => {
    const carry: SettingRow = { ...heal, key: "cash.max_encumbrance", label: "Carry coins up to" };
    const oncollect = vi.fn();
    const { container } = render_({
      settings: { ...settings, rows: [flee, carry, heal] },
      collectItems: [{ name: "darkwood ring", count: 4 }],
      oncollect,
    });
    const row = container.querySelector('[data-key="collect_items"]')!;
    expect(row.previousElementSibling!.getAttribute("data-key")).toBe("cash.max_encumbrance");
    expect(row.querySelector(".collect-name")!.textContent).toBe("darkwood ring");
    // Add one: the whole list goes.
    await fireEvent.input(screen.getByLabelText("item to collect"), { target: { value: "black diamond" } });
    await fireEvent.input(screen.getByLabelText("how many to collect"), { target: { value: "10" } });
    await fireEvent.submit(row.querySelector("form")!);
    expect(oncollect).toHaveBeenLastCalledWith("a", [
      { name: "darkwood ring", count: 4 },
      { name: "black diamond", count: 10 },
    ]);
    // A new count, then remove it.
    await fireEvent.change(screen.getByLabelText("how many darkwood ring"), { target: { value: "2" } });
    expect(oncollect).toHaveBeenLastCalledWith("a", [{ name: "darkwood ring", count: 2 }]);
    await fireEvent.click(screen.getByLabelText("stop collecting darkwood ring"));
    expect(oncollect).toHaveBeenLastCalledWith("a", []);
  });

  it("shows the chosen attack spell, and no list for a character with none", () => {
    const attack: SettingRow = { ...heal, key: "spells.attack", label: "Attack spells" };
    const rows = [flee, attack, heal];
    const { container } = render_({
      settings: { ...settings, rows },
      attackSpells: [{ short: "isto", name: "ice storm", mana: 20 }],
      attackSpell: "isto",
    });
    expect((container.querySelector('[data-key="attack_spell"] select') as HTMLSelectElement).value).toBe("isto");
    cleanup();
    const none = render_({ settings: { ...settings, rows } });
    expect(none.container.querySelector('[data-key="attack_spell"]')).toBeNull();
  });

  it("hides the advanced settings with 'all' off", async () => {
    const { container } = render_();
    await fireEvent.click(screen.getByLabelText("all"));
    expect(container.querySelector('[data-key="bot.leg_tries"]')).toBeNull();
  });

  it("saves a number, a switch and a word to the layer being edited", async () => {
    const onsave = vi.fn();
    const { container } = render_({ onsave });
    const input = container.querySelector('[data-key="health.flee_below_hp"] input') as HTMLInputElement;
    await fireEvent.input(input, { target: { value: "40" } });
    await fireEvent.change(input);
    expect(onsave).toHaveBeenLastCalledWith("a", "character", [{ key: "health.flee_below_hp", value: 40 }]);
    await fireEvent.click(container.querySelector('[data-key="cash.gold"] input') as HTMLInputElement);
    expect(onsave).toHaveBeenLastCalledWith("a", "character", [{ key: "cash.gold", value: true }]);
    const select = container.querySelector('[data-key="spells.heal"] select') as HTMLSelectElement;
    await fireEvent.change(select, { target: { value: "off" } });
    expect(onsave).toHaveBeenLastCalledWith("a", "character", [{ key: "spells.heal", value: "off" }]);
  });

  it("sends nothing for a number out of range and marks the box", async () => {
    const onsave = vi.fn();
    const { container } = render_({ onsave });
    const input = container.querySelector('[data-key="health.flee_below_hp"] input') as HTMLInputElement;
    await fireEvent.input(input, { target: { value: "200" } });
    await fireEvent.change(input);
    expect(onsave).not.toHaveBeenCalled();
    expect(input.classList.contains("bad")).toBe(true);
  });

  it("resets a value the file sets, and only those", async () => {
    const onsave = vi.fn();
    const { container } = render_({ onsave });
    expect(container.querySelector('[data-key="spells.heal"] .reset')).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "reset Flee below" }));
    expect(onsave).toHaveBeenCalledWith("a", "character", [{ key: "health.flee_below_hp" }]);
  });

  it("asks once when it opens, and does not ask again for every answer", async () => {
    const onrequest = vi.fn();
    const { component, rerender } = render_({ onrequest }) as unknown as {
      component: unknown;
      rerender: (p: Record<string, unknown>) => Promise<void>;
    };
    void component;
    expect(onrequest).toHaveBeenCalledTimes(1);
    expect(onrequest).toHaveBeenCalledWith("a", "character");
    // Answers arriving (a reload's, a save's) change `settings`, which must not ask again.
    for (let i = 0; i < 3; i++) await rerender({ settings: { ...settings, rows: [flee, heal, gold, leg] } });
    expect(onrequest).toHaveBeenCalledTimes(1);
  });

  it("shows only the answer for the layer being edited", async () => {
    const onrequest = vi.fn();
    const { container, rerender } = render_({ onrequest }) as unknown as {
      container: HTMLElement;
      rerender: (p: Record<string, unknown>) => Promise<void>;
    };
    await fireEvent.click(screen.getByRole("button", { name: "my defaults" }));
    // The answer for the character's file is still in: it is not shown as the defaults'.
    expect(container.querySelector('[data-key="health.flee_below_hp"]')).toBeNull();
    expect(container.textContent).toContain("Asking the brain");
    await rerender({ settings: { ...settings, layer: "mine" } });
    expect(container.querySelector('[data-key="health.flee_below_hp"]')).not.toBeNull();
  });

  it("asks for another layer's file", async () => {
    const onrequest = vi.fn();
    render_({ onrequest });
    await fireEvent.click(screen.getByRole("button", { name: "my defaults" }));
    expect(onrequest).toHaveBeenCalledWith("a", "mine");
  });

  it("says when there is no brain or no answer yet", () => {
    const off = render_({ attached: false });
    expect(off.container.textContent).toContain("No brain attached");
    off.unmount();
    const wait = render_({ settings: undefined });
    expect(wait.container.textContent).toContain("Asking the brain");
  });
});
