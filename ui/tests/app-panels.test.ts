// @vitest-environment jsdom
// The whole page with a pretend gateway: a panel over the new page's view (C-175) keeps the
// keyboard, Esc and ? close what they should and nothing more.
import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../src/App.svelte";
import { PROTOCOL, type SessionInfo, type ToClient } from "../src/proto";

class FakeSocket {
  static last: FakeSocket | null = null;
  readyState = 0;
  onopen: ((ev: unknown) => void) | null = null;
  onmessage: ((ev: { data: unknown }) => void) | null = null;
  onclose: ((ev: unknown) => void) | null = null;
  onerror: ((ev: unknown) => void) | null = null;
  constructor(readonly url: string) {
    FakeSocket.last = this;
  }
  send() {}
  close() {
    this.readyState = 3;
  }
  receive(m: ToClient) {
    this.onmessage?.({ data: JSON.stringify(m) });
  }
}

const session = (id: string, name: string): SessionInfo => ({ id, name, server: "local", state: "realm", last_seq: 0 });

beforeEach(() => {
  vi.stubGlobal("WebSocket", FakeSocket);
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {} }));
  history.replaceState(null, "", "/?ui=new");
  // Today's page measures its terminals' font; jsdom has none to load.
  Object.defineProperty(document, "fonts", { value: { load: () => Promise.resolve([]) }, configurable: true });
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

async function start() {
  render(App);
  const socket = FakeSocket.last!;
  socket.readyState = 1;
  socket.onopen?.({});
  socket.receive({
    type: "welcome",
    protocol: PROTOCOL,
    server_build: "test",
    sessions: [session("a", "Aria"), session("b", "Bram")],
  });
  await tick();
}

describe("a panel over the new page's view (C-175)", () => {
  it("keeps the keyboard: picking a character in Dev leaves focus in the panel, not on the input line", async () => {
    await start();
    await fireEvent.keyDown(window, { key: "d", code: "KeyD", altKey: true });
    const dialog = screen.getByRole("dialog", { name: "Dev" });
    expect(dialog.contains(document.activeElement)).toBe(true);
    await fireEvent.click(within(dialog).getByRole("tab", { name: /Bram/ }));
    await tick();
    expect(within(dialog).getByRole("tab", { name: /Bram/ }).getAttribute("aria-selected")).toBe("true");
    expect(dialog.contains(document.activeElement)).toBe(true);
    // Alt+2 focuses Bram's card under the panel, and the keyboard stays in the panel too.
    await fireEvent.keyDown(window, { key: "1", code: "Digit1", altKey: true });
    await tick();
    expect(dialog.contains(document.activeElement)).toBe(true);
    // The view under it takes no focus at all.
    expect(document.querySelector(".body > .view")?.hasAttribute("inert")).toBe(true);
  });

  it("closes Help with ? and leaves it closed", async () => {
    await start();
    const line = document.activeElement as HTMLElement;
    expect(line.tagName).toBe("INPUT");
    await fireEvent.keyDown(line, { key: "?" });
    const help = screen.getByRole("dialog", { name: "Help" });
    expect(document.querySelector(".body > .view")?.hasAttribute("inert")).toBe(true);
    expect(help.contains(document.activeElement)).toBe(true);
    // Even a ? that reaches the input line (sent there directly) is Help's: it closes, and
    // does not go on to the line, whose ? would open Help again.
    await fireEvent.keyDown(line, { key: "?" });
    await tick();
    expect(screen.queryByRole("dialog", { name: "Help" })).toBeNull();
    // Back on the input line, under nothing.
    expect(document.querySelector(".body > .view")?.hasAttribute("inert")).toBe(false);
    expect(document.activeElement?.tagName).toBe("INPUT");
  });

  const menu = async (label: string) => {
    await fireEvent.click(screen.getByRole("button", { name: "Menu" }));
    // As a real click does, the item takes focus; it is gone once the menu closes.
    const item = screen.getByRole("menuitem", { name: new RegExp(`^${label}`) });
    item.focus();
    await fireEvent.click(item);
    await tick();
  };

  it("gives the keyboard back to the input line when a panel opened from the menu closes", async () => {
    await start();
    await menu("Parties");
    const parties = screen.getByRole("dialog", { name: "Parties" });
    expect(parties.contains(document.activeElement)).toBe(true);
    await fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    await tick();
    await tick();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Input line");
  });

  it("closes the menu with Esc before the panel under it", async () => {
    await start();
    await fireEvent.keyDown(window, { key: "b", code: "KeyB", altKey: true });
    expect(screen.getByRole("dialog", { name: "Blessings" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Menu" }));
    expect(screen.getByRole("menu")).toBeTruthy();
    await fireEvent.keyDown(document.activeElement ?? window, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    expect(screen.getByRole("dialog", { name: "Blessings" })).toBeTruthy();
    await fireEvent.keyDown(document.activeElement ?? window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("does not open a panel again after a trip to the old page and back", async () => {
    await start();
    await fireEvent.keyDown(window, { key: "a", code: "KeyA", altKey: true });
    expect(screen.getByRole("dialog", { name: "Accounts" })).toBeTruthy();
    await menu("Old page");
    await fireEvent.click(screen.getByRole("button", { name: /new look/ }));
    await tick();
    expect(screen.getByRole("button", { name: "Menu" })).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
