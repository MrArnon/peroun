import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { ContextBar, NEAR_LIMIT_PERCENT } from "../../src/chat/ContextBar";
import { allRules, decls, isPrint, ruleMatches } from "./css";

afterEach(cleanup);

const rules = allRules().filter((r) => !isPrint(r) && r.at.length === 0);
const declared = (el: Element) =>
  new Map(rules.filter((r) => ruleMatches(r, el)).flatMap((r) => decls(r.body)));
const meter = () => screen.getByRole("meter", { name: "Context window" });
const follows = (a: Node, b: Node) => !!(a.compareDocumentPosition(b) & 4);

// Icons in the bar outside its track.
const icons = (bar: Element, track: Element) =>
  Array.from(bar.querySelectorAll("svg")).filter((svg) => !track.contains(svg));

// The nearest declared value from the element up to the bar.
const inherited = (el: Element, prop: string, stop: Element) => {
  for (let at: Element | null = el; at; at = at.parentElement) {
    const v = declared(at).get(prop);
    if (v) return v;
    if (at === stop) break;
  }
  return undefined;
};

const bar = (track: Element) => {
  const own = track.closest(".context-bar") ?? track.parentElement;
  expect(own).not.toBeNull();
  return own as Element;
};

test("context_label_shows_the_percentage", () => {
  expect(NEAR_LIMIT_PERCENT).toBe(80);

  render(<ContextBar usedTokens={46000} windowTokens={200000} />);
  const track = meter();
  expect(track).toHaveAttribute("aria-valuenow", "23");
  expect(track).toHaveAttribute("aria-valuetext", "23% used, 46,000 of 200,000 tokens");
  const label = screen.getByText("Context 23%");
  expect(label).toBeVisible();
  expect(track.contains(label), "the label sits after the track").toBe(false);
  expect(follows(track, label), "the label sits after the track").toBe(true);
  expect(bar(track).contains(label)).toBe(true);
  expect(inherited(label, "font-size", bar(track))).toBe("var(--text-caption)");
  expect(inherited(label, "color", bar(track))).toBe("var(--muted-fg)");
  expect(icons(bar(track), track), "no warning below the limit").toHaveLength(0);
  cleanup();

  render(<ContextBar usedTokens={170000} windowTokens={200000} />);
  const near = meter();
  expect(near).toHaveAttribute("aria-valuenow", "85");
  expect(near).toHaveAttribute(
    "aria-valuetext",
    "85% used, 170,000 of 200,000 tokens, nearly full",
  );
  const warned = screen.getByText("Context 85%");
  expect(warned).toBeVisible();
  expect(follows(near, warned)).toBe(true);
  expect(screen.queryByText("85% context")).toBeNull();
  const warning = icons(bar(near), near);
  expect(warning, "the warning icon shows from the limit").toHaveLength(1);
  const tinted = (el: Element | null): boolean => {
    for (let at = el; at && at !== bar(near).parentElement; at = at.parentElement) {
      const d = declared(at);
      if ([d.get("color"), d.get("fill"), d.get("stroke")].some((v) => /var\(--warn/.test(v ?? "")))
        return true;
    }
    return false;
  };
  expect(tinted(warning[0]), "the icon takes the warning colour").toBe(true);
  cleanup();

  render(<ContextBar usedTokens={159000} windowTokens={200000} />);
  expect(screen.getByText("Context 80%")).toBeVisible();
  expect(icons(bar(meter()), meter())).toHaveLength(1);
  cleanup();

  render(<ContextBar usedTokens={157000} windowTokens={200000} />);
  expect(screen.getByText("Context 79%")).toBeVisible();
  expect(icons(bar(meter()), meter())).toHaveLength(0);
});

test("context_tooltip_names_the_tokens", () => {
  render(<ContextBar usedTokens={46000} windowTokens={200000} />);
  const holder = meter().closest("[title]");
  expect(holder).not.toBeNull();
  expect(holder).toHaveAttribute("title", "Context window: 46,000 of 200,000 tokens used (23%)");
  expect(meter()).toHaveAccessibleName("Context window");
  cleanup();

  render(<ContextBar usedTokens={170000} windowTokens={200000} />);
  expect(meter().closest("[title]")).toHaveAttribute(
    "title",
    "Context window: 170,000 of 200,000 tokens used (85%)",
  );
});
