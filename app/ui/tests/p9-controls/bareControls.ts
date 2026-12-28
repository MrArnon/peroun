// Self-contained so the headless release check can run it in the page as it is.

const CONTROLS = "button, input, select, textarea";
const OWN_LOOK = new Set(["hidden", "checkbox", "radio", "range"]);
const SIDES = ["Top", "Right", "Bottom", "Left"] as const;
// The system's ButtonFace as engines resolve it, light and dark.
const BUTTON_FACE = new Set([
  "buttonface",
  "rgb(239, 239, 239)",
  "rgb(240, 240, 240)",
  "rgb(233, 233, 237)",
  "rgb(107, 107, 107)",
]);

type Style = (el: Element) => CSSStyleDeclaration;

function prop(s: CSSStyleDeclaration, name: string): string {
  const value = (s as unknown as Record<string, unknown>)[name];
  return typeof value === "string" ? value.trim().toLowerCase() : "";
}

function shown(el: Element, style: Style): boolean {
  const own = style(el);
  if (["hidden", "collapse"].includes(prop(own, "visibility"))) return false;
  for (let at: Element | null = el; at; at = at.parentElement) {
    if (prop(style(at), "display") === "none") return false;
  }
  const check = (el as Element & { checkVisibility?: () => boolean }).checkVisibility;
  return typeof check === "function" ? check.call(el) : true;
}

function browserLook(s: CSSStyleDeclaration): boolean {
  const styles = SIDES.map((side) => prop(s, `border${side}Style`));
  if (styles.some((v) => v === "outset" || v === "inset")) return true;
  const widths = SIDES.map((side) => prop(s, `border${side}Width`));
  const face = prop(s, "backgroundColor")
    .replace(/\s+/g, " ")
    .replace(/,(?! )/g, ", ");
  return widths.every((w) => w === "2px") && BUTTON_FACE.has(face);
}

export function bareControls(root: ParentNode, style: Style): Element[] {
  return [...root.querySelectorAll(CONTROLS)].filter((el) => {
    const type = (el.getAttribute("type") ?? "").toLowerCase();
    if (el.tagName === "INPUT" && OWN_LOOK.has(type)) return false;
    return shown(el, style) && browserLook(style(el));
  });
}
