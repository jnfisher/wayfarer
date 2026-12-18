import { describe, expect, it } from "vitest";
import { blessingLines, partyLines } from "../src/lib/settings";
import type { Blessings, PartyStatus } from "../src/proto";

describe("the lists kept with the bot, shown in the settings view", () => {
  it("lists ticked blessings and who they are kept on", () => {
    const b: Blessings = {
      session: "a",
      spells: [
        { short: "bles", name: "bless", mana: 5, chosen: true, on: true, others: [{ name: "Riley", chosen: true, on: false }] },
        { short: "bark", name: "barkskin", mana: 8, chosen: false, on: false, others: [] },
        { short: "sped", name: "speed", mana: 10, chosen: false, on: false, others: [{ name: "Riley", chosen: true, on: true }] },
      ],
    };
    expect(blessingLines(b)).toEqual(["bless: on itself, Riley", "speed: on Riley"]);
    expect(blessingLines(undefined)).toEqual([]);
  });

  it("says who leads, follows, guards and attacks last", () => {
    const parties: PartyStatus[] = [
      {
        party: { id: "p", leader: "a", followers: ["b", "c"], guards: [{ guard: "a", ward: "b" }], attack_last: "c" },
        members: [],
      },
    ];
    const name = (id: string) => ({ a: "Lexi", b: "Penny", c: "Sasha" })[id] ?? id;
    expect(partyLines(parties, "b", name)).toEqual(["Lexi leads; Penny, Sasha follow", "Lexi guards Penny", "Sasha attacks last"]);
    expect(partyLines(parties, "z", name)).toBeUndefined();
  });
});
