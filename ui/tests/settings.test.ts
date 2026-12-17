// @vitest-environment jsdom
// The settings view (C-174): sections, rulers, the summary in words, search, "only what's set
// here" and reset.
import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import Settings from "../src/settings/Settings.svelte";
import Ruler from "../src/settings/Ruler.svelte";
import {
  HP_RULER,
  MANA_RULER,
  crossing,
  dragTo,
  lineOff,
  markLimits,
  placeTags,
  searchRows,
  sectionCounts,
  sectionItems,
  sectionOf,
  sectionRows,
  sectionSummary,
  stepChange,
  type SettingsMessage,
} from "../src/lib/settings";
import type { SettingRow, SettingValue } from "../src/proto";

afterEach(cleanup);
// The rulers measure their width (bind:clientWidth), which jsdom cannot.
vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });

/** A row as the brain sends it. */
function row(
  key: string,
  section: string,
  label: string,
  value: SettingValue,
  more: Partial<SettingRow> & { min?: number; max?: number; options?: string[] } = {},
): SettingRow {
  const { min, max, options, ...rest } = more;
  const kind: SettingRow["kind"] =
    typeof value === "number"
      ? { kind: "int", min: min ?? 0, max: max ?? 100 }
      : typeof value === "boolean"
        ? { kind: "bool" }
        : { kind: "choice", options: options ?? ["auto", "off"] };
  return {
    key,
    label,
    help: `${label}: what it does, in a sentence.`,
    group: key.split(".")[0],
    section,
    tier: "standard",
    kind,
    unit: typeof value === "number" ? "%" : "",
    default: value,
    value,
    source: "default",
    ...rest,
  };
}

/** A character's rows: enough of the catalogue for every section's words. */
function rows(over: Record<string, SettingValue> = {}, own: Record<string, SettingValue> = {}): SettingRow[] {
  const list = [
    row("health.flee_below_hp", "staying_alive", "Flee below", 25, { max: 90, tier: "essential" }),
    row("health.rest_below_hp", "staying_alive", "Rest below", 60, { min: 10, max: 99, tier: "essential", source: "preset" }),
    row("health.rest_until_hp", "staying_alive", "Rest until", 85, { min: 20, tier: "essential" }),
    row("health.rest_quiet_room", "staying_alive", "Walk to a quiet room to rest", false),
    row("health.hangup", "staying_alive", "Hang up when nearly dead", true),
    row("health.hangup_below_hp", "staying_alive", "Hang up below", 10, { min: 1, max: 30 }),
    row("bot.style", "staying_alive", "Style", "balanced", { options: ["careful", "balanced", "bold"], tier: "essential" }),
    row("health.flee_rooms", "staying_alive", "Rooms to flee through", 6, { min: 1, max: 30, unit: "rooms" }),
    row("movement.sneak", "fighting", "Sneak", false),
    row("health.rest_mana_below", "fighting", "Rest for mana below", 0, { max: 90, tier: "essential" }),
    row("health.rest_mana_until", "fighting", "Rest for mana until", 90, { min: 20, tier: "essential" }),
    row("spells.attack", "fighting", "Attack spells", "auto", { tier: "essential" }),
    row("spells.attack_mana_above", "fighting", "Cast attack spells while mana is above", 15, { max: 90, tier: "advanced" }),
    row("spells.max_casts_per_monster", "fighting", "Most attack casts at one monster", 0, { max: 50, unit: "casts" }),
    row("spells.area", "fighting", "Area spells", "auto"),
    row("spells.area_min_monsters", "fighting", "Fewest monsters for an area spell", 3, { min: 2, max: 10, unit: "monsters" }),
    row("spells.area_mana_above", "fighting", "Cast area spells while mana is above", 30, { max: 90, tier: "advanced" }),
    row("spells.area_max_casts", "fighting", "Most area casts in a fight", 0, { max: 50, unit: "casts" }),
    row("combat.backstab", "fighting", "Open with a backstab", true),
    row("combat.attack_command", "fighting", "Attack with", "a", { options: ["a", "bash", "bs"], tier: "essential" }),
    row("spells.heal", "healing", "Healing spells", "auto", { tier: "essential" }),
    row("spells.heal_resting_below_hp", "healing", "Heal while resting below", 60, { max: 99 }),
    row("spells.heal_in_combat_below_hp", "healing", "Heal in a fight below", 50, { min: 10, max: 90, tier: "advanced" }),
    row("spells.bless_mana_above", "healing", "Bless only above mana", 20, { max: 90, tier: "advanced" }),
    row("health.boss_hangup_below_hp", "boss_fights", "Boss fight: hang up below", 10, { min: 1, max: 30 }),
    row("spells.boss_max_casts_per_monster", "boss_fights", "Boss fight: most attack casts at one monster", 10, { max: 50 }),
    row("spells.boss_area_max_casts", "boss_fights", "Boss fight: most area casts in a fight", 0, { max: 50 }),
    row("party.rank", "party", "Party rank", "front", { options: ["front", "mid", "back"] }),
    row("cash.platinum", "coins", "Pick up platinum", true, { tier: "essential" }),
    row("cash.runic", "coins", "Pick up runic coins", true, { tier: "essential" }),
    row("cash.gold", "coins", "Pick up gold", false, { tier: "essential" }),
    row("cash.max_encumbrance", "coins", "Carry coins up to", "medium", { options: ["light", "medium", "heavy"], tier: "essential" }),
    row("bot.log_off", "travel", "Leaving the realm", "hangup", { options: ["hangup", "clean"], tier: "advanced" }),
    row("movement.search_limit", "travel", "Search for a hidden exit up to", 300, { min: 1, max: 1000, unit: "tries" }),
  ];
  return list.map((r) => {
    const value = over[r.key] ?? own[r.key] ?? r.value;
    return { ...r, value, ...(r.key in own ? { own: own[r.key], source: "character" } : {}) };
  });
}

const byKey = (list: SettingRow[], key: string) => list.find((r) => r.key === key)!;

describe("sections", () => {
  it("puts each row in the section the brain says, and one from an older brain by its group", () => {
    const r = rows();
    expect(sectionOf(byKey(r, "bot.style"))).toBe("staying_alive");
    expect(sectionOf(byKey(r, "health.rest_mana_below"))).toBe("fighting");
    expect(sectionOf({ ...byKey(r, "cash.gold"), section: "" })).toBe("coins");
    expect(sectionRows(r, "boss_fights", "all", false).map((x) => x.key)).toEqual([
      "health.boss_hangup_below_hp",
      "spells.boss_max_casts_per_monster",
      "spells.boss_area_max_casts",
    ]);
    // Essentials: the essential tier alone.
    expect(sectionRows(r, "boss_fights", "essentials", false)).toEqual([]);
    expect(sectionRows(r, "staying_alive", "essentials", false).map((x) => x.key)).toEqual([
      "health.flee_below_hp",
      "health.rest_below_hp",
      "health.rest_until_hp",
      "bot.style",
    ]);
  });

  it("puts the lists kept with the bot after the setting they go with", () => {
    const items = sectionItems(rows(), "fighting", "all", false, ["attack_spell", "area_spell", "collect_items"]);
    const keys = items.map((i) => (i.kind === "row" ? i.row.key : i.id));
    expect(keys.indexOf("attack_spell")).toBe(keys.indexOf("spells.attack") + 1);
    expect(keys.indexOf("area_spell")).toBe(keys.indexOf("spells.area") + 1);
    expect(keys).not.toContain("collect_items");
    const coins = sectionItems(rows(), "coins", "all", false, ["collect_items"]);
    expect(coins.at(-1)).toEqual({ kind: "extra", id: "collect_items" });
  });
});

describe("the rulers", () => {
  it("refuses a crossing where the brain enforces the order, and says why", () => {
    const r = rows();
    // flee < rest below <= rest until.
    expect(crossing(r, "health.flee_below_hp", 60)).toBe("Flee below must stay under Rest below (60%)");
    expect(crossing(r, "health.flee_below_hp", 59)).toBeUndefined();
    expect(crossing(r, "health.rest_below_hp", 25)).toBe("Rest below must stay over Flee below (25%)");
    expect(crossing(r, "health.rest_below_hp", 86)).toBe("Rest below must stay at or under Rest until (85%)");
    expect(crossing(r, "health.rest_below_hp", 85)).toBeUndefined();
    expect(crossing(r, "health.rest_until_hp", 59)).toBe("Rest until must stay at or over Rest below (60%)");
    // No order on the hang-up line or the heals: the brain enforces none.
    expect(crossing(r, "health.hangup_below_hp", 30)).toBeUndefined();
    expect(crossing(r, "spells.heal_in_combat_below_hp", 90)).toBeUndefined();
  });

  it("checks the order against the values in force, and not for a file a more specific one overrides", () => {
    // This character's file sets flee at 55 over rest below 70; my defaults set rest below 50.
    const r = rows({ "health.flee_below_hp": 55, "health.rest_below_hp": 70 }).map((x) =>
      x.key === "health.rest_below_hp" ? { ...x, own: 50, source: "character" } : x.key === "health.flee_below_hp" ? { ...x, source: "character" } : x,
    );
    // Editing my defaults: rest below there moves nothing in force, so nothing crosses.
    expect(crossing(r, "health.rest_below_hp", 52, "mine")).toBeUndefined();
    expect(markLimits(r, "health.rest_below_hp", "mine")).toEqual({ min: 10, max: 99 });
    // Editing this character's file: rest below must stay over flee (55, in force).
    expect(crossing(r, "health.rest_below_hp", 52)).toBe("Rest below must stay over Flee below (55%)");
  });

  it("keeps a dragged mark between its neighbours and inside its range", () => {
    const r = rows();
    expect(markLimits(r, "health.flee_below_hp")).toEqual({ min: 0, max: 59 });
    expect(markLimits(r, "health.rest_below_hp")).toEqual({ min: 26, max: 85 });
    expect(markLimits(r, "health.rest_until_hp")).toEqual({ min: 60, max: 100 });
    expect(dragTo(r, "health.flee_below_hp", 0.9)).toBe(59);
    expect(dragTo(r, "health.rest_below_hp", 0.1)).toBe(26);
    expect(dragTo(r, "health.hangup_below_hp", 0.5)).toBe(30);
    expect(dragTo(r, "health.rest_until_hp", 0.734)).toBe(73);
  });

  it("shows a line that is off as off, not at zero", () => {
    expect(lineOff(rows({ "health.hangup": false }), "health.hangup_below_hp")).toBe("hanging up is off");
    expect(lineOff(rows(), "health.hangup_below_hp")).toBeUndefined();
    expect(lineOff(rows(), "health.rest_mana_below")).toBe("off at 0");
    expect(lineOff(rows(), "health.rest_mana_until")).toBe("rest for mana is off");
    expect(lineOff(rows({ "spells.attack": "off" }), "spells.attack_mana_above")).toBe("attack spells are off");
    expect(lineOff(rows({ "spells.heal": "off" }), "spells.heal_in_combat_below_hp")).toBe("healing spells are off");
  });

  it("will not let a mark be dragged or keyed past its neighbour", async () => {
    const onset = vi.fn();
    const { container } = render(Ruler, { ruler: HP_RULER, rows: rows(), onset });
    const bar = container.querySelector(".bar") as HTMLElement;
    bar.getBoundingClientRect = () => ({ left: 0, width: 200, top: 0, height: 10, right: 200, bottom: 10, x: 0, y: 0, toJSON: () => ({}) });
    const flee = screen.getByRole("slider", { name: "Flee below" });
    expect(flee.getAttribute("aria-valuenow")).toBe("25");
    expect(flee.getAttribute("aria-valuemax")).toBe("59");
    // Dragged to 90%: it stops under rest below.
    await fireEvent.pointerDown(flee, { clientX: 50 });
    await fireEvent.pointerMove(window, { clientX: 180 });
    expect(flee.getAttribute("aria-valuenow")).toBe("59");
    await fireEvent.pointerUp(window);
    expect(onset).toHaveBeenCalledWith("health.flee_below_hp", 59);
    // Rest until at rest below's line: one more step down is refused, so nothing is sent.
    onset.mockClear();
    render(Ruler, { ruler: HP_RULER, rows: rows({ "health.rest_until_hp": 60 }), onset });
    const until = screen.getAllByRole("slider", { name: "Rest until" }).at(-1)!;
    await fireEvent.keyDown(until, { key: "ArrowLeft" });
    expect(onset).not.toHaveBeenCalled();
    await fireEvent.keyDown(until, { key: "ArrowRight" });
    expect(onset).toHaveBeenCalledWith("health.rest_until_hp", 61);
  });

  it("steps on from a value sent and not yet shown back, and drops it once shown", async () => {
    const onset = vi.fn();
    const { rerender } = render(Ruler, { ruler: HP_RULER, rows: rows(), onset });
    const flee = screen.getByRole("slider", { name: "Flee below" });
    await fireEvent.keyDown(flee, { key: "ArrowRight" });
    await fireEvent.keyDown(flee, { key: "ArrowRight" });
    expect(onset.mock.calls).toEqual([
      ["health.flee_below_hp", 26],
      ["health.flee_below_hp", 27],
    ]);
    expect(flee.getAttribute("aria-valuenow")).toBe("27");
    // The brain shows the first: the mark stays on the second, still on its way.
    await rerender({ ruler: HP_RULER, rows: rows({ "health.flee_below_hp": 26 }), onset });
    expect(screen.getByRole("slider", { name: "Flee below" }).getAttribute("aria-valuenow")).toBe("27");
    // And the second: nothing is pending, the rows are the truth again.
    await rerender({ ruler: HP_RULER, rows: rows({ "health.flee_below_hp": 27 }), onset });
    await rerender({ ruler: HP_RULER, rows: rows({ "health.flee_below_hp": 20 }), onset });
    expect(screen.getByRole("slider", { name: "Flee below" }).getAttribute("aria-valuenow")).toBe("20");
  });

  it("keeps a value on its way to one character off the next one's ruler, and off another layer", async () => {
    const onset = vi.fn();
    const { rerender } = render(Ruler, { ruler: HP_RULER, rows: rows(), owner: "a", onset });
    await fireEvent.keyDown(screen.getByRole("slider", { name: "Flee below" }), { key: "ArrowRight" });
    expect(screen.getByRole("slider", { name: "Flee below" }).getAttribute("aria-valuenow")).toBe("26");
    // Bram, with the same flee line: his mark is his own value, and a step goes on from it.
    await rerender({ ruler: HP_RULER, rows: rows(), owner: "b", onset });
    const flee = screen.getByRole("slider", { name: "Flee below" });
    expect(flee.getAttribute("aria-valuenow")).toBe("25");
    await fireEvent.keyDown(flee, { key: "ArrowRight" });
    expect(onset.mock.calls.at(-1)).toEqual(["health.flee_below_hp", 26]);
    // The same for another layer of the same character.
    await rerender({ ruler: HP_RULER, rows: rows(), owner: "b", layer: "server", onset });
    expect(screen.getByRole("slider", { name: "Flee below" }).getAttribute("aria-valuenow")).toBe("25");
  });

  it("lists the lines that are off under the bar, with no mark", () => {
    render(Ruler, { ruler: MANA_RULER, rows: rows({ "spells.area": "off" }), onset: () => {} });
    expect(screen.queryByRole("slider", { name: "Rest for mana below" })).toBeNull();
    expect(screen.queryByRole("slider", { name: "Cast area spells while mana is above" })).toBeNull();
    expect(screen.getByRole("slider", { name: "Cast attack spells while mana is above" })).toBeTruthy();
    expect(screen.getByText(/area \(area spells are off\)/)).toBeTruthy();
  });

  it("places tags so that none covers another", () => {
    const tags = [
      { key: "a", value: 50, text: "heal in a fight 50%", side: "above" as const },
      { key: "b", value: 60, text: "heal resting 60%", side: "above" as const },
      { key: "c", value: 60, text: "rest below 60%", side: "below" as const },
      { key: "d", value: 10, text: "hang up 10%", side: "above" as const },
    ];
    // 600 px wide: a and b are 60 px apart, too close for one lane; b goes below, then c out.
    expect(placeTags(tags, 600)).toEqual({
      d: { side: "above", lane: 0 },
      a: { side: "above", lane: 0 },
      b: { side: "below", lane: 0 },
      c: { side: "below", lane: 1 },
    });
    // Far apart, each on its own side by the bar.
    expect(placeTags([tags[3], { ...tags[1], value: 90 }], 600)).toEqual({ d: { side: "above", lane: 0 }, b: { side: "above", lane: 0 } });
  });

  it("steps a number one at a time, and not past its range", () => {
    const r = rows();
    expect(stepChange(byKey(r, "health.flee_rooms"), 1)).toEqual({ key: "health.flee_rooms", value: 7 });
    expect(stepChange(byKey(rows({ "health.hangup_below_hp": 30 }), "health.hangup_below_hp"), 1)).toBeUndefined();
    expect(stepChange(byKey(r, "health.hangup"), 1)).toBeUndefined();
  });
});

describe("the summary in words", () => {
  it("says a section's values in force", () => {
    const r = rows({ "health.rest_below_hp": 40 });
    expect(sectionSummary("staying_alive", r)).toEqual([
      "Rests below 40% until 85%, where it stands.",
      "Flees below 25% through up to 6 rooms.",
      "Hangs up below 10%.",
      "Plays balanced.",
    ]);
    expect(sectionSummary("staying_alive", rows({ "health.hangup": false, "health.rest_quiet_room": true, "bot.style": "bold" }))).toEqual([
      "Rests below 60% until 85%, in a quiet room nearby.",
      "Flees below 25% through up to 6 rooms.",
      "Never hangs up.",
      "Plays bold.",
    ]);
  });

  it("says how it fights, heals, carries and travels", () => {
    expect(sectionSummary("fighting", rows({ "spells.max_casts_per_monster": 4 }))).toEqual([
      "Attacks with “a”.",
      "Casts attack spells while mana is above 15%, at most 4 casts at one monster.",
      "Area spells on 3 or more monsters while mana is above 30%.",
      "Never rests for mana.",
    ]);
    expect(
      sectionSummary("fighting", rows({ "spells.attack": "off", "spells.area": "off", "movement.sneak": true, "health.rest_mana_below": 30 })),
    ).toEqual(["Attacks with “a”, sneaking and opening with a backstab.", "Weapons only: no attack spells.", "No area spells.", "Rests for mana below 30% until 90%."]);
    expect(sectionSummary("healing", rows())[0]).toBe("Heals itself in a fight below 50% and while resting below 60%.");
    expect(sectionSummary("healing", rows({ "spells.heal": "off" }))[0]).toBe("Casts no heals on itself: it only rests.");
    expect(sectionSummary("boss_fights", rows())).toEqual([
      "In boss fight mode it never flees, and hangs up below 10%.",
      "Attack casts at one monster: at most 10 casts; area casts a fight: no limit, whatever the mana.",
    ]);
    expect(sectionSummary("coins", rows(), { collect: 2 })).toEqual([
      "Picks up platinum and runic coins, up to a medium load.",
      "Collects 2 items off the floor.",
    ]);
    expect(sectionSummary("coins", rows({ "cash.platinum": false, "cash.runic": false }))).toEqual(["Picks up no coins."]);
    expect(sectionSummary("travel", rows())).toEqual(["Leaves the realm by hanging up.", "Searches up to 300 times for a hidden exit."]);
  });
});

describe("search", () => {
  it("finds by label, by help and by key, across sections, in the sections' order", () => {
    const r = rows();
    expect(searchRows(r, "flee below").rows.map((x) => x.key)).toEqual(["health.flee_below_hp"]);
    expect(searchRows(r, "what it does").rows.length).toBe(r.length);
    expect(searchRows(r, "boss_area").rows.map((x) => x.key)).toEqual(["spells.boss_area_max_casts"]);
    // "mana" is in Fighting, Healing and blessings: Fighting's first.
    const mana = searchRows(r, "MANA").rows.map((x) => sectionOf(x));
    expect(mana[0]).toBe("fighting");
    expect(mana.at(-1)).toBe("healing");
    // Every word must be there; nothing for nonsense.
    expect(searchRows(r, "flee zzz").rows).toEqual([]);
    // The lists kept with the bot are found too.
    expect(searchRows(r, "spell").extras.map((e) => e.id)).toEqual(["attack_spell", "area_spell"]);
    expect(searchRows(r, "monster rules").extras.map((e) => e.id)).toContain("monster_rules");
  });
});

describe("only what's set here", () => {
  it("keeps the rows the file sets, and counts them by section", () => {
    const r = rows({}, { "health.flee_below_hp": 30, "spells.max_casts_per_monster": 4 });
    expect(sectionRows(r, "staying_alive", "all", true).map((x) => x.key)).toEqual(["health.flee_below_hp"]);
    expect(sectionRows(r, "coins", "all", true)).toEqual([]);
    const counts = sectionCounts(r, "all", false);
    expect(counts.staying_alive).toEqual({ rows: 8, set: 1 });
    expect(counts.fighting.set).toBe(1);
    expect(counts.monster_rules).toEqual({ rows: 0, set: 0 });
    expect(searchRows(r, "flee", "all", true).rows.map((x) => x.key)).toEqual(["health.flee_below_hp"]);
  });
});

describe("the view", () => {
  const sessions = [
    { id: "a", name: "Aria", server: "silvermere", state: "realm", last_seq: 0 },
    { id: "b", name: "Bram", server: "silvermere", state: "closed", last_seq: 0 },
  ] as never;

  function mount(layer = "character", list = rows({}, { "health.flee_below_hp": 30 })) {
    const msg: SettingsMessage = {
      type: "settings",
      session: "a",
      layer,
      files: [{ layer: "character", path: "/data/characters/aria.toml", exists: true }],
      rows: list,
    };
    const props = {
      sessions,
      focusedId: "a",
      characters: { a: { class: "Witchunter", bot: { state: "running", collect_items: [], monster_rules: [] } } } as never,
      settings: { a: msg },
      attached: true,
      onfocus: vi.fn(),
      onrequest: vi.fn(),
      onsave: vi.fn(),
      onrule: vi.fn(),
      onattackspell: vi.fn(),
      onareaspell: vi.fn(),
      oncollect: vi.fn(),
    };
    const r = render(Settings, props);
    return { ...props, ...r };
  }

  it("asks for the character's file, opens on Staying alive with its summary and ruler, and changes character from the top", async () => {
    const p = mount();
    expect(p.onrequest).toHaveBeenCalledWith("a", "character");
    const section = screen.getByRole("region", { name: "Staying alive" });
    expect(within(section).getByLabelText("In plain words").textContent).toMatch(/^Rests below 60% until 85%, where it stands\. Flees below 30%/);
    expect(within(section).getByRole("slider", { name: "Flee below" })).toBeTruthy();
    expect(screen.getByText("/data/characters/aria.toml")).toBeTruthy();
    expect(screen.getByText(/1 set here/)).toBeTruthy();
    await fireEvent.click(screen.getByRole("tab", { name: /Bram/ }));
    expect(p.onfocus).toHaveBeenCalledWith("b");
    await fireEvent.click(within(screen.getByRole("navigation", { name: "Sections" })).getByRole("button", { name: /^Coins and items/ }));
    expect(screen.getByRole("region", { name: "Coins and items" })).toBeTruthy();
    expect(screen.getByText("Collect items")).toBeTruthy();
  });

  it("sends a number in order, and refuses one that crosses another line without sending it", async () => {
    const p = mount();
    const box = screen.getByRole("textbox", { name: "Flee below" }) as HTMLInputElement;
    await fireEvent.change(box, { target: { value: "40" } });
    expect(p.onsave).toHaveBeenCalledWith("a", "character", [{ key: "health.flee_below_hp", value: 40 }]);
    p.onsave.mockClear();
    await fireEvent.change(box, { target: { value: "70" } });
    expect(p.onsave).not.toHaveBeenCalled();
    expect(screen.getByText("Flee below must stay under Rest below (60%)")).toBeTruthy();
    // New rows (another line moved) clear the reason: it was about the lines as they were.
    await p.rerender({
      settings: { a: { ...p.settings.a, rows: rows({ "health.rest_below_hp": 80 }, { "health.flee_below_hp": 30 }) } },
    });
    expect(screen.queryByText("Flee below must stay under Rest below (60%)")).toBeNull();
  });

  it("resets a value the file sets, and shows the source of the others", async () => {
    const p = mount();
    const flee = document.querySelector('[data-key="health.flee_below_hp"]') as HTMLElement;
    expect(within(flee).getByText("set here")).toBeTruthy();
    const rest = document.querySelector('[data-key="health.rest_below_hp"]') as HTMLElement;
    expect(within(rest).getByText("class & style")).toBeTruthy();
    expect(within(rest).queryByRole("button", { name: /reset/ })).toBeNull();
    await fireEvent.click(within(flee).getByRole("button", { name: "reset Flee below" }));
    expect(p.onsave).toHaveBeenCalledWith("a", "character", [{ key: "health.flee_below_hp" }]);
  });

  it("shows only what the file sets, and searches every section in place", async () => {
    const p = mount();
    await fireEvent.click(screen.getByRole("switch", { name: /Only what's set here/ }));
    const section = screen.getByRole("region", { name: "Staying alive" });
    expect(section.querySelectorAll("[data-key]").length).toBe(1);
    await fireEvent.click(screen.getByRole("switch", { name: /Only what's set here/ }));
    const search = screen.getByRole("searchbox", { name: "Search every setting" });
    await fireEvent.input(search, { target: { value: "mana" } });
    const results = screen.getByRole("region", { name: "Search results" });
    expect(within(results).getAllByText("in Fighting").length).toBeGreaterThan(0);
    expect(within(results).getAllByText("in Healing and blessings").length).toBeGreaterThan(0);
    // Changed in place.
    await fireEvent.change(within(results).getByRole("textbox", { name: "Bless only above mana" }), { target: { value: "25" } });
    expect(p.onsave).toHaveBeenCalledWith("a", "character", [{ key: "spells.bless_mana_above", value: 25 }]);
    await fireEvent.keyDown(search, { key: "Escape" });
    expect(screen.queryByRole("region", { name: "Search results" })).toBeNull();
  });

  it("asks for another file's values when the file changes, and waits for that answer", async () => {
    const p = mount();
    await fireEvent.click(screen.getByRole("button", { name: "This server" }));
    expect(p.onrequest).toHaveBeenLastCalledWith("a", "server");
    expect(screen.getByText(/Asking the brain for Aria's settings/)).toBeTruthy();
  });
});
