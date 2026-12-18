/**
 * `use:fitText`: keeps a one-line number inside its box by telling CSS how many characters it
 * holds (`--chars`), so a style can shrink the font for long values (a damage total in the
 * millions) with container units. Also puts the full text in the title.
 */
export function fitText(node: HTMLElement) {
  const set = () => {
    const text = node.textContent ?? "";
    node.style.setProperty("--chars", String(Math.max(1, text.length)));
    node.title = text;
  };
  set();
  const watch = new MutationObserver(set);
  watch.observe(node, { characterData: true, childList: true, subtree: true });
  return { destroy: () => watch.disconnect() };
}
