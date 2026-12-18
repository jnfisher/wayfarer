import { describe, expect, it } from "vitest";
import { expText, rulesBadge } from "../src/lib/header";
import type { CharacterState } from "../src/proto";

describe("expText", () => {
  it("groups thousands and adds the percent", () => {
    expect(expText({ exp: 1230, exp_percent: 45 })).toBe("1,230 (45%)");
    expect(expText({ exp: 1230 })).toBe("1,230");
    expect(expText({})).toBe("--");
  });
});

describe("the rule-set badge", () => {
  it("shows 1.20 once detected, and nothing while unknown or on 1.11p", () => {
    const c = (rules?: string): CharacterState => ({
      level: 3,
      class: "Warrior",
      ...(rules ? { rule_set: { rules, probes: 1, help: [] } } : {}),
    });
    expect(rulesBadge(c("1.20"))).toBe("1.20");
    expect(rulesBadge(c("unknown"))).toBe("");
    expect(rulesBadge(c("1.11p"))).toBe("");
    expect(rulesBadge(c())).toBe("");
  });
});
