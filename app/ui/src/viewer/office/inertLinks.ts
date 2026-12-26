export function makeLinksInert(root: ShadowRoot | HTMLElement): void {
  for (const a of root.querySelectorAll("a")) {
    const href = a.getAttribute("href");
    if (href !== null) {
      a.setAttribute("title", href);
      a.removeAttribute("href");
    }
    a.setAttribute("role", "link");
    a.setAttribute("aria-disabled", "true");
    a.setAttribute("tabindex", "-1");
  }
}

export function blockLinkClicks(root: ShadowRoot): () => void {
  const block = (event: Event) => {
    const target = event.composedPath()[0];
    const el =
      target instanceof Element ? target : target instanceof Node ? target.parentElement : null;
    if (el?.closest("a")) {
      event.preventDefault();
      event.stopPropagation();
    }
  };
  root.addEventListener("click", block, true);
  root.addEventListener("auxclick", block, true);
  return () => {
    root.removeEventListener("click", block, true);
    root.removeEventListener("auxclick", block, true);
  };
}
