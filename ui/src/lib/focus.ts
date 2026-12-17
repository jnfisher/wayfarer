// Focus comes into an overlay when it opens, so typing and Esc are its own and not the input
// line's or a terminal's underneath; it goes back where it was when the overlay closes (C-175).

export function takeFocus(node: HTMLElement): { destroy: () => void } {
  const before = document.activeElement;
  node.focus();
  return {
    destroy() {
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    },
  };
}

/** `inert` while `on`: under a panel nothing takes a click, Tab or focus (C-175). Set as the
 * attribute, which the input line also checks before it takes the keyboard. */
export function inertWhile(node: HTMLElement, on: boolean): { update: (on: boolean) => void } {
  node.toggleAttribute("inert", on);
  return { update: (next) => node.toggleAttribute("inert", next) };
}
