// A character's numbers as words for the pane's header and the Command card (docs/web-ui.md,
// "The pane"): the total exp and the rule-set badge.

import type { CharacterState } from "../proto";

export const UNKNOWN = "--";

/** The rule-set badge (docs/web-ui.md "The pane"): `1.20` once the brain knows the server plays
 * Quicksilver 1.20; nothing otherwise (stock 1.11p, not known yet, or no brain). */
export function rulesBadge(c: CharacterState): string {
  return c.rule_set?.rules === "1.20" ? "1.20" : "";
}

/** `1,230 (45%)`, `1,230` without the percent, `--` without the exp. */
export function expText(c: CharacterState): string {
  if (c.exp === undefined) return UNKNOWN;
  const exp = c.exp.toLocaleString("en-US");
  return c.exp_percent === undefined ? exp : `${exp} (${c.exp_percent}%)`;
}
