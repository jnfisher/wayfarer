// The settings view's rows (lib/settings.ts): checked before they are sent, and shown in words.
import { describe, expect, it } from "vitest";
import { numberChange, resetChange, show, sourceLabel } from "../src/lib/settings";
import type { SettingRow } from "../src/proto";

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

describe("the settings rows", () => {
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
