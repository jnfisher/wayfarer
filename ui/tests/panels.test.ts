// @vitest-environment jsdom
// The new page's panels (C-175): Parties, Blessings, the gear planner, Stats, Accounts, Dev and
// Help open over the view from the menu and their keys, one at a time, in one frame.
import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import Panel from "../src/shell/Panel.svelte";
import Help from "../src/Help.svelte";
import { MENU, OVER_PANELS, overPanelOf, togglePanel } from "../src/lib/shell";
import { NEW_KEY_ROWS } from "../src/lib/keys";
import type { SessionInfo } from "../src/proto";

afterEach(cleanup);

const squash = (s: string) => s.replace(/\s+/g, " ").trim();
const session = (id: string, name: string, state: SessionInfo["state"] = "realm"): SessionInfo => ({
  id,
  name,
  server: "local",
  state,
  last_seq: 0,
});

describe("which panel is open", () => {
  it("is one at a time: a key opens its panel in place of another, and again closes it", () => {
    expect(togglePanel(null, "parties")).toBe("parties");
    expect(togglePanel("parties", "parties")).toBeNull();
    expect(togglePanel("parties", "dev")).toBe("dev");
    expect(togglePanel("help", "gear")).toBe("gear");
  });

  it("covers every item of the menu that is not a view, the map or the way back", () => {
    const panels = MENU.map((m) => m.item).filter((i) => overPanelOf(i) !== null);
    expect(panels).toEqual(["parties", "blessings", "gear", "stats", "accounts", "dev", "help"]);
    // Map is its own panel, Settings and Monster rules the settings view, Old page today's page.
    expect(overPanelOf("map")).toBeNull();
    expect(overPanelOf("settings")).toBeNull();
    expect(overPanelOf("monster-rules")).toBeNull();
    expect(overPanelOf("old")).toBeNull();
    // Each panel's key is the menu's.
    for (const p of OVER_PANELS) expect(MENU.find((m) => m.item === p.panel)!.keys).toBe(p.keys);
    // The ones about one character: Stats and Dev pick it at their top; the planner has its own.
    expect(OVER_PANELS.filter((p) => p.character).map((p) => p.panel)).toEqual(["stats", "dev"]);
  });
});

describe("the panel's frame", () => {
  const body = createRawSnippet(() => ({ render: () => `<p>the panel</p>` }));

  it("has the title and key, the characters to pick from, and a close button; focus comes in and goes back", async () => {
    const opener = document.createElement("input");
    document.body.append(opener);
    opener.focus();
    const onfocus = vi.fn();
    const onclose = vi.fn();
    const { unmount } = render(Panel, {
      title: "Dev",
      keys: "Alt+D",
      sessions: [session("a", "Aria"), session("b", "Bram", "closed")],
      focusedId: "a",
      onfocus,
      onclose,
      children: body,
    });
    const dialog = screen.getByRole("dialog", { name: "Dev" });
    expect(document.activeElement).toBe(dialog);
    expect(within(dialog).getByText("Alt+D")).toBeTruthy();
    expect(within(dialog).getByText("the panel")).toBeTruthy();
    const tabs = within(dialog).getAllByRole("tab");
    expect(tabs.map((t) => [t.textContent, t.getAttribute("aria-selected")])).toEqual([
      ["Aria", "true"],
      ["Bram", "false"],
    ]);
    await fireEvent.click(tabs[1]);
    expect(onfocus).toHaveBeenCalledWith("b");
    await fireEvent.click(within(dialog).getByRole("button", { name: /Esc/ }));
    expect(onclose).toHaveBeenCalledOnce();
    unmount();
    expect(document.activeElement).toBe(opener);
    opener.remove();
  });

  it("has no characters at its top for a panel about all of them", () => {
    render(Panel, { title: "Parties", keys: "Alt+P", onclose: () => {}, children: body });
    expect(screen.queryByRole("tablist")).toBeNull();
  });
});

describe("the new page's help", () => {
  it("lists the new page's table, by group, with no box of its own", () => {
    render(Help, { frame: "page" });
    const help = screen.getByLabelText("wayfarer help");
    expect(screen.queryByRole("dialog")).toBeNull();
    const rows = [...help.querySelectorAll("h3 + table tr")].map((tr) => [
      squash(tr.querySelector("th")!.textContent!),
      squash(tr.querySelector("td")!.textContent!),
    ]);
    expect(rows).toEqual(NEW_KEY_ROWS.map((r) => [squash(r.keys), squash(r.does)]));
    const groups = [...help.querySelectorAll("h3")].map((h) => h.textContent);
    expect(groups).toEqual(["Views", "Panels", "The pane", "The input line", "Keys mode", "The map", "The bot"]);
  });
});
