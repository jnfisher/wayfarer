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
