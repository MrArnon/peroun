import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { createChatStore } from "../../src/chat/sessionStore";
import { COMPOSER_NARROW_PX } from "../../src/releaseLimits";
import { resetApi } from "../workspace/helpers";
import { allRules, decls, isPrint, type Rule, ruleMatches, rulesFor, valuesFor } from "./css";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const PILLS = [
  { name: "Model: Big", value: "Big" },
  { name: "Effort: High", value: "High" },
  { name: "Mode: Manual (from your settings)", value: "Manual" },
];

let store: ReturnType<typeof createChatStore>;
const rules: Rule[] = allRules().filter((r) => !isPrint(r));

const send = (event: Record<string, unknown>) =>
  act(() => {
    store.dispatch("k1", event as never);
  });

const mount = () => {
  store = createChatStore();
  render(<ChatView sessionKey="k1" title="My chat" cwd="/tmp/project" store={store} />);
  send({ kind: "modeRequested", mode: null });
  send({ kind: "settingsMode", mode: "default" });
  send({
    kind: "models",
    models: [{ value: "big", displayName: "Big", description: "", effortLevels: ["low", "high"] }],
    current: "big",
    effort: "high",
  });
};

const pill = (name: string) => screen.getByRole("button", { name });
const on = (el: Element) => rules.filter((r) => ruleMatches(r, el));
const plain = (rs: Rule[]) => rs.filter((r) => r.at.length === 0);
const declared = (el: Element) => new Map(plain(on(el)).flatMap((r) => decls(r.body)));

// The shrink factor each flex declaration gives, in source order.
function shrinkValues(rs: Rule[]): number[] {
  const out: number[] = [];
  for (const [k, v] of rs.flatMap((r) => decls(r.body))) {
    if (k === "flex-shrink") out.push(Number(v));
    if (k !== "flex") continue;
    if (v === "none") out.push(0);
    else if (v === "auto" || v === "initial") out.push(1);
    else {
      const nums = v.split(" ").filter((t) => /^\d+(?:\.\d+)?$/.test(t));
      out.push(nums.length > 1 ? Number(nums[1]) : 1);
    }
  }
  return out;
}

beforeEach(resetApi);
afterEach(cleanup);

test("toolbar_is_one_row_at_every_width", () => {
  mount();
  const toolbar = document.querySelector(".composer-toolbar");
  expect(toolbar).not.toBeNull();
  const own = on(toolbar as Element);
  expect(valuesFor(plain(own), "display")).toContain("flex");
  for (const v of valuesFor(own, "flex-wrap")) expect(v, "the toolbar never wraps").toBe("nowrap");
  for (const v of valuesFor(own, "flex-flow")) expect(v).not.toMatch(/(?:^| )wrap(?:-reverse)?\b/);

  const group = toolbar?.querySelector(".composer-pills") as HTMLElement;
  expect(group, "the pills sit in their own group").not.toBeNull();
  const groupRules = on(group);
  expect(declared(group).get("min-width")).toBe("0");
  const flex = valuesFor(plain(groupRules), "flex");
  expect(flex.some((v) => v === "1 1 auto")).toBe(true);
  expect(
    shrinkValues(groupRules).every((s) => s > 0),
    "the group may shrink",
  ).toBe(true);

  const attach = screen.getByRole("button", { name: "Attach files" });
  const sendButton = screen.getByRole("button", { name: "Send" });
  expect(toolbar?.contains(attach)).toBe(true);
  expect(group.contains(attach)).toBe(false);
  expect(group.contains(sendButton)).toBe(false);
  const follows = (a: Node, b: Node) => !!(a.compareDocumentPosition(b) & 4);
  expect(follows(attach, group), "attach, then the pills").toBe(true);
  expect(follows(group, sendButton), "the pills, then send").toBe(true);

  for (const { name, value } of PILLS) {
    const p = pill(name);
    expect(group.contains(p), name).toBe(true);
    const pillRules = on(p);
    expect(declared(p).get("min-width"), `${name} may shrink`).toBe("0");
    expect(
      shrinkValues(pillRules).every((s) => s > 0),
      `${name} may shrink`,
    ).toBe(true);

    const values = Array.from(p.querySelectorAll("*")).filter((el) => {
      const d = declared(el);
      return (
        (el.textContent ?? "").includes(value) &&
        d.get("min-width") === "0" &&
        d.get("overflow") === "hidden" &&
        d.get("text-overflow") === "ellipsis" &&
        d.get("white-space") === "nowrap"
      );
    });
    expect(values.length, `${name}: the value cuts with an ellipsis`).toBeGreaterThan(0);
    for (const svg of Array.from(p.querySelectorAll("svg"))) {
      expect(values[0].contains(svg), `${name}: icons stay outside the value`).toBe(false);
    }
  }

  const sendShrink = shrinkValues(on(sendButton));
  expect(sendShrink.length, "send declares its flex").toBeGreaterThan(0);
  expect(
    sendShrink.every((s) => s === 0),
    "send never shrinks",
  ).toBe(true);
  for (const selector of [".composer-send", ".composer-stop"]) {
    const shrink = shrinkValues(rulesFor(rules, selector));
    expect(shrink.length, `${selector} declares its flex`).toBeGreaterThan(0);
    expect(
      shrink.every((s) => s === 0),
      `${selector} never shrinks`,
    ).toBe(true);
  }
});

const CLIPS = ["overflow", "overflow-x", "overflow-y"];

test("open_menus_are_never_clipped", () => {
  for (const { name } of PILLS) {
    mount();
    fireEvent.click(pill(name));
    const menu = screen.getByRole("menu");
    expect(menu.closest(".composer-pills"), `${name}: the menu sits with its pill`).not.toBeNull();
    const view = menu.closest(".chat-view");
    expect(view, `${name}: the menu opens inside the chat view`).not.toBeNull();

    for (let el = menu.parentElement; el && el !== view; el = el.parentElement) {
      const where = `${name}: ${el.tagName.toLowerCase()}.${el.className}`;
      const style = el.style;
      for (const prop of CLIPS) {
        const inline = style.getPropertyValue(prop);
        if (inline) expect(inline, where).toBe("visible");
      }
      for (const r of on(el)) {
        for (const prop of CLIPS) {
          for (const v of valuesFor([r], prop)) {
            expect(v, `${where} via ${r.file} ${r.selector}`).toBe("visible");
          }
        }
        for (const v of valuesFor([r], "contain")) {
          expect(v, `${where} via ${r.selector}`).not.toMatch(/\b(?:paint|strict|content)\b/);
        }
      }
    }
    cleanup();
  }
});

const CONTAINER = /^@container\s+([\w-]+\s+)?(?:not\s+)?\(/i;

// The container query's name, when it names one, for a width below the narrow limit.
function narrowQuery(at: string): { name: string | null } | null {
  const head = at.match(CONTAINER);
  if (!head) return null;
  const n = COMPOSER_NARROW_PX;
  const below = (v: number) => v >= n - 1 && v < n;
  const max = at.match(/max-width\s*:\s*(\d+(?:\.\d+)?)px/);
  const lt = at.match(/width\s*<\s*(\d+(?:\.\d+)?)px/);
  const le = at.match(/width\s*<=\s*(\d+(?:\.\d+)?)px/);
  const ok =
    (max && below(Number(max[1]))) || (lt && Number(lt[1]) === n) || (le && below(Number(le[1])));
  return ok ? { name: head[1]?.trim() ?? null } : null;
}

function hiddenText(el: Element, hiders: Rule[]): { hidden: string; shown: string } {
  const live = Array.from(el.querySelectorAll("*"));
  const copy = el.cloneNode(true) as Element;
  const copies = Array.from(copy.querySelectorAll("*"));
  const hidden: number[] = [];
  live.forEach((node, i) => {
    if (hidden.some((j) => live[j].contains(node))) return;
    if (hiders.some((r) => ruleMatches(r, node))) hidden.push(i);
  });
  const norm = (t: string) => t.replace(/\s+/g, " ").trim();
  const words = norm(hidden.map((i) => live[i].textContent ?? "").join(" "));
  for (const i of hidden) copies[i].remove();
  return { hidden: words, shown: norm(copy.textContent ?? "") };
}

test("narrow_boxes_hide_suffixes_not_names", () => {
  expect(COMPOSER_NARROW_PX).toBe(420);
  mount();
  const view = document.querySelector(".chat-view") as HTMLElement;
  expect(view).not.toBeNull();
  const viewRules = plain(on(view));
  expect(valuesFor(viewRules, "container-type")).toContain("size");

  const composer = screen.getByRole("textbox", { name: "Message" }).closest(".composer");
  expect(composer).not.toBeNull();
  for (const el of [composer as Element, ...Array.from(composer?.querySelectorAll("*") ?? [])]) {
    for (const r of on(el)) {
      for (const [k, v] of decls(r.body)) {
        if (k === "container-type")
          expect(v, `no container on the box: ${r.selector}`).toBe("normal");
        expect(k, `no container on the box: ${r.selector}`).not.toBe("container");
      }
    }
  }

  const names = [
    ...valuesFor(viewRules, "container-name"),
    ...valuesFor(viewRules, "container").map((v) => v.split("/")[0]),
  ].flatMap((v) => v.trim().split(" "));
  const hiders = rules.filter((r) => {
    const queries = r.at.map(narrowQuery).filter((q) => q !== null);
    if (queries.length === 0) return false;
    if (!queries.every((q) => q.name === null || names.includes(q.name))) return false;
    return decls(r.body).some(([k, v]) => k === "display" && v === "none");
  });
  expect(hiders.length, "a rule hides the suffixes in a narrow chat view").toBeGreaterThan(0);

  const effort = hiddenText(pill("Effort: High"), hiders);
  expect(effort.hidden.toLowerCase()).toBe("effort");
  expect(effort.shown).toContain("High");

  const mode = hiddenText(pill("Mode: Manual (from your settings)"), hiders);
  expect(["", "(from your settings)"]).toContain(mode.hidden);
  expect(mode.shown).toContain("Manual");

  const model = hiddenText(pill("Model: Big"), hiders);
  expect(model.hidden).toBe("");
  expect(model.shown).toContain("Big");

  for (const button of Array.from(view.querySelectorAll(".composer-toolbar button"))) {
    expect(
      hiders.some((r) => ruleMatches(r, button)),
      `${button.getAttribute("aria-label") ?? button.textContent} stays`,
    ).toBe(false);
  }
  expect(screen.getByRole("button", { name: "Effort: High" })).toBeInTheDocument();
  expect(
    screen.getByRole("button", { name: "Mode: Manual (from your settings)" }),
  ).toBeInTheDocument();
});
