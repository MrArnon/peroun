import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { createChatStore } from "../../src/chat/sessionStore";
import { COMPOSER_ROW_MIN_PX, COMPOSER_TIGHT_PX } from "../../src/releaseLimits";
import { allRules, decls, isPrint, type Rule, ruleMatches, valuesFor } from "../p9-composer/css";
import { mocks, resetApi } from "../workspace/helpers";
import { installLayout, models, resizeTo, restoreLayout } from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

let store: ReturnType<typeof createChatStore>;
const rules: Rule[] = allRules().filter((r) => !isPrint(r));
const on = (el: Element) => rules.filter((r) => ruleMatches(r, el));

const send = (event: Record<string, unknown>) =>
  act(() => {
    store.dispatch("k1", event as never);
  });

const mount = (mode = "plan") => {
  render(<ChatView sessionKey="k1" title="Fake chat" cwd="/tmp/project" store={store} />);
  send({
    kind: "ready",
    agentSessionId: "s1",
    model: "big",
    permissionMode: mode,
    cwd: "/tmp/project",
    mcpServers: [],
    slashCommands: [],
  });
  send(models());
};

const CONTAINER = /^@container\s+([\w-]+\s+)?(?:not\s+)?\(/i;

// The container query's name, when it names one, for a width below the tight limit.
function tightQuery(at: string): { name: string | null } | null {
  const head = at.match(CONTAINER);
  if (!head) return null;
  const n = COMPOSER_TIGHT_PX;
  const below = (v: number) => v >= n - 1 && v < n;
  const max = at.match(/max-width\s*:\s*(\d+(?:\.\d+)?)px/);
  const lt = at.match(/width\s*<\s*(\d+(?:\.\d+)?)px/);
  const le = at.match(/width\s*<=\s*(\d+(?:\.\d+)?)px/);
  const ok =
    (max && below(Number(max[1]))) || (lt && Number(lt[1]) === n) || (le && below(Number(le[1])));
  return ok ? { name: head[1]?.trim() ?? null } : null;
}

// The rules that apply below the tight limit of the chat view and hide what they match.
function tightHiders(): Rule[] {
  const view = document.querySelector(".chat-view") as HTMLElement;
  expect(view).not.toBeNull();
  const viewRules = on(view).filter((r) => r.at.length === 0);
  expect(valuesFor(viewRules, "container-type")).toContain("size");
  const names = [
    ...valuesFor(viewRules, "container-name"),
    ...valuesFor(viewRules, "container").map((v) => v.split("/")[0]),
  ].flatMap((v) => v.trim().split(" "));
  return rules.filter((r) => {
    const queries = r.at.map(tightQuery).filter((q) => q !== null);
    if (queries.length === 0) return false;
    if (!queries.every((q) => q.name === null || names.includes(q.name))) return false;
    return decls(r.body).some(([k, v]) => k === "display" && v === "none");
  });
}

const hiddenBy = (el: Element, hiders: Rule[], upTo: Element) => {
  for (let node: Element | null = el; node && node !== upTo; node = node.parentElement) {
    if (hiders.some((r) => ruleMatches(r, node))) return true;
  }
  return false;
};

function shownText(el: Element, hiders: Rule[]): { hidden: string; shown: string } {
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

beforeEach(() => {
  localStorage.clear();
  resetApi();
  for (const name of ["agentSetMode", "agentSetModel", "agentSetEffort", "agentPrompt"]) {
    mocks[name] = vi.fn().mockResolvedValue(undefined);
  }
  installLayout(800);
  store = createChatStore();
});

afterEach(() => {
  cleanup();
  restoreLayout();
  localStorage.clear();
});

test("tight_row_below_300_px", () => {
  expect(COMPOSER_TIGHT_PX).toBe(300);
  expect(COMPOSER_ROW_MIN_PX).toBe(180);
  mount();
  const hiders = tightHiders();
  expect(hiders.length, "a container rule below 300 px hides parts of the row").toBeGreaterThan(0);

  const group = document.querySelector(".composer-pills") as HTMLElement;
  expect(group).not.toBeNull();
  const effort = screen.getByRole("button", { name: "Effort: High" });
  expect(hiddenBy(effort, hiders, group), "the effort pill hides").toBe(true);
  expect(hiders.some((r) => ruleMatches(r, group))).toBe(false);

  const model = screen.getByRole("button", { name: /^Model: Big/ });
  expect(hiddenBy(model, hiders, group), "the model pill stays").toBe(false);
  expect(shownText(model, hiders).shown).toContain("Big");
  const mode = screen.getByRole("button", { name: /^Mode: Plan/ });
  expect(hiddenBy(mode, hiders, group), "the mode pill stays").toBe(false);

  const toolbar = document.querySelector(".composer-toolbar") as HTMLElement;
  for (const name of ["Send", "Attach files"]) {
    const button = screen.getByRole("button", { name });
    expect(hiddenBy(button, hiders, toolbar), `${name} keeps its place`).toBe(false);
  }
  for (const r of rules.filter((x) => x.at.some((a) => tightQuery(a)))) {
    if (!ruleMatches(r, toolbar)) continue;
    for (const v of valuesFor([r], "flex-wrap")) expect(v, "still one row").toBe("nowrap");
  }
});

test("the_mode_pill_keeps_its_name_when_icon_only", () => {
  mount("plan");
  resizeTo(250);
  const pill = screen.getByRole("button", { name: /^Mode: Plan/ });
  expect(pill.querySelector("svg"), "the pill has its icon").not.toBeNull();
  const hiders = tightHiders();
  const text = shownText(pill, hiders);
  expect(text.hidden).toContain("Plan");
  expect(text.shown).not.toContain("Plan");
  for (const svg of Array.from(pill.querySelectorAll("svg"))) {
    expect(hiddenBy(svg, hiders, pill), "the icon shows").toBe(false);
  }
  expect(pill).toHaveAccessibleName(/^Mode: Plan/);
  expect(pill.getAttribute("title") ?? "").toContain("Plan");

  fireEvent.click(pill);
  expect(screen.getByRole("menu")).toBeInTheDocument();
});

const effortGroup = (menu: HTMLElement) => within(menu).queryByRole("group", { name: "Effort" });

const openModelMenu = () => {
  const open = screen.queryByRole("menu");
  if (open) fireEvent.keyDown(open, { key: "Escape" });
  fireEvent.click(screen.getByRole("button", { name: /^Model: Big/ }));
  return screen.getByRole("menu", { name: "Model" });
};

test("effort_joins_the_model_menu_when_tight", () => {
  mount();
  resizeTo(400);
  const wide = openModelMenu();
  expect(effortGroup(wide), "no effort in the model menu when wide").toBeNull();
  fireEvent.keyDown(wide, { key: "Escape" });

  resizeTo(COMPOSER_TIGHT_PX);
  const atLimit = openModelMenu();
  expect(effortGroup(atLimit), "300 px is not tight").toBeNull();
  fireEvent.keyDown(atLimit, { key: "Escape" });

  resizeTo(COMPOSER_TIGHT_PX - 1);
  const pill = screen.getByRole("button", { name: /^Model: Big/ });
  pill.focus();
  fireEvent.keyDown(pill, { key: "ArrowDown" });
  const menu = screen.getByRole("menu", { name: "Model" });
  const group = effortGroup(menu) as HTMLElement;
  expect(group, "the effort levels join the model menu").not.toBeNull();
  const low = within(group).getByRole("menuitemradio", { name: "Low" });
  const high = within(group).getByRole("menuitemradio", { name: "High" });
  expect(high).toHaveAttribute("aria-checked", "true");
  expect(low).toHaveAttribute("aria-checked", "false");
  const items = within(menu).getAllByRole("menuitemradio");
  expect(items.at(-2), "the group comes last").toBe(low);
  expect(items.at(-1)).toBe(high);

  expect(document.activeElement).toBe(within(menu).getByRole("menuitemradio", { name: "Big" }));
  fireEvent.keyDown(menu, { key: "ArrowDown" });
  expect(document.activeElement).toBe(within(menu).getByRole("menuitemradio", { name: "Small" }));
  fireEvent.keyDown(menu, { key: "ArrowDown" });
  expect(document.activeElement, "arrows reach the effort levels").toBe(low);
  fireEvent.keyDown(menu, { key: "End" });
  expect(document.activeElement).toBe(high);
  fireEvent.keyDown(menu, { key: "ArrowUp" });
  expect(document.activeElement).toBe(low);
  fireEvent.keyDown(menu, { key: "Enter" });
  expect(mocks.agentSetEffort).toHaveBeenCalledWith("k1", "low");
  expect(mocks.agentSetModel).not.toHaveBeenCalled();

  resizeTo(COMPOSER_ROW_MIN_PX);
  const narrow = openModelMenu();
  fireEvent.click(
    within(effortGroup(narrow) as HTMLElement).getByRole("menuitemradio", { name: "High" }),
  );
  expect(mocks.agentSetEffort).toHaveBeenLastCalledWith("k1", "high");

  resizeTo(600);
  const again = openModelMenu();
  expect(effortGroup(again), "wide again: the effort pill has it").toBeNull();
});
