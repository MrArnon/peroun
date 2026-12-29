import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { DEFAULT_ROW, effortName, modelName, NOT_REPORTED } from "../../src/chat/values";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

type Rows = Parameters<typeof modelName>[0];

let seq = 0;
const push = (event: Record<string, unknown>, sessionKey = "k1") =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const ready = (permissionMode = "default") => ({
  kind: "ready",
  agentSessionId: "s1",
  model: "m-big-1",
  permissionMode,
  cwd: "/tmp/project",
  mcpServers: [],
  slashCommands: [],
});

const defaultRow = {
  value: "default",
  displayName: "Default (recommended)",
  description: "Picks for you",
  effortLevels: [],
  resolvedModel: "m-big-1",
};

const bigRow = {
  value: "big",
  displayName: "Big 1",
  description: "Largest synthetic model",
  effortLevels: ["low", "medium", "high"],
  resolvedModel: "m-big-1",
};

const smallRow = {
  value: "small",
  displayName: "Small 1",
  description: "Smallest synthetic model",
  effortLevels: [],
};

const models = (rows: unknown[], current: string | null, effort: string | null = null) => ({
  kind: "models",
  models: rows,
  current,
  effort,
});

const mountChat = () =>
  render(<ChatView sessionKey="k1" title="My chat" profileName="Work" cwd="/tmp/project" />);

const describedBy = (el: Element) =>
  (el.getAttribute("aria-describedby") ?? "")
    .split(/\s+/)
    .filter(Boolean)
    .map((id) => document.getElementById(id)?.textContent ?? "")
    .join(" ")
    .trim();

const visibleText = (el: HTMLElement) => {
  const described = new Set((el.getAttribute("aria-describedby") ?? "").split(/\s+/));
  const copy = el.cloneNode(true) as HTMLElement;
  for (const node of Array.from(copy.querySelectorAll("*"))) {
    const hiddenClass = /visually-hidden|sr-only/.test(node.getAttribute("class") ?? "");
    if (node.hasAttribute("hidden") || (node.id && described.has(node.id)) || hiddenClass) {
      node.remove();
    }
  }
  return (copy.textContent ?? "").replace(/\s+/g, " ").trim();
};

const detailOf = (item: HTMLElement) => {
  const described = describedBy(item);
  if (described) return described;
  const name = item.getAttribute("aria-label") ?? "";
  const text = (item.textContent ?? "").replace(/\s+/g, " ").trim();
  return text.startsWith(name) ? text.slice(name.length).trim() : text;
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.agentSetModel = vi.fn().mockResolvedValue(undefined);
  mocks.agentSetEffort = vi.fn().mockResolvedValue(undefined);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("default_row_shows_the_model_it_resolves_to", () => {
  mountChat();
  push(models([defaultRow, bigRow], "default"));

  const pill = screen.getByRole("button", { name: "Model: Big 1" });
  expect(visibleText(pill)).toBe("Big 1");
  expect(visibleText(pill)).not.toMatch(/Default/);
  expect(pill).toHaveAttribute("title", "Model: Big 1, your agent's default");

  push(models([defaultRow], "default"));
  const resolved = screen.getByRole("button", { name: "Model: m-big-1" });
  expect(visibleText(resolved)).toBe("m-big-1");
  expect(visibleText(resolved)).not.toMatch(/Default/);
});

test("menu_names_the_default_row_by_its_model", () => {
  mountChat();
  push(models([defaultRow, bigRow, smallRow], "big"));

  const pill = screen.getByRole("button", { name: "Model: Big 1" });
  expect(pill).toHaveAttribute("title", "Model: Big 1");
  fireEvent.click(pill);
  const menu = screen.getByRole("menu", { name: "Model" });
  const items = within(menu).getAllByRole("menuitemradio", { name: "Big 1" });
  expect(items).toHaveLength(2);
  expect(detailOf(items[0])).toMatch(/^Your agent's default · Picks for you/);
  expect(detailOf(items[1])).not.toMatch(/^Your agent's default/);
  expect(within(menu).queryByRole("menuitemradio", { name: /Default/ })).toBeNull();

  fireEvent.click(items[0]);
  expect(mocks.agentSetModel).toHaveBeenCalledWith("k1", "default");
});

test("effort_pill_shows_the_level", () => {
  mountChat();
  push(ready());
  push(models([bigRow, smallRow], "big", "medium"));

  const pill = screen.getByRole("button", { name: "Effort: Medium" });
  expect(visibleText(pill)).toMatch(/^Medium\s*effort$/);
  expect(pill).toHaveAttribute("title", "Effort: Medium");
});

test("unknown_values_say_not_reported", () => {
  mountChat();
  push(models([bigRow, smallRow], null));

  const model = screen.getByRole("button", { name: `Model: ${NOT_REPORTED}` });
  expect(model).toHaveAccessibleName("Model: not reported");
  expect(visibleText(model)).toBe("Model");
  expect(model).toHaveAttribute("title", "The agent has not reported its model yet");

  push(models([bigRow, smallRow], "big", null));
  const effort = screen.getByRole("button", { name: "Effort: not reported" });
  expect(visibleText(effort)).toBe("Effort");
  expect(effort).toHaveAttribute("title", "The agent has not reported its effort level yet");
  expect(screen.queryByRole("button", { name: /^(Model|Effort): .*Default/ })).toBeNull();
});

test("mode_pill_shows_only_the_mode", async () => {
  localStorage.setItem("peroun.defaultMode", "settings");
  mocks.knownRepos.mockResolvedValue(["/work/alpha"]);
  const App = (await import("../../src/App")).default;
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/alpha" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  await screen.findByRole("tab", { name: /alpha/ });
  const key = (await mocks.agentStart.mock.results[0].value) as string;
  push({ ...ready("default"), cwd: "/work/alpha" }, key);

  const pill = await screen.findByRole("button", { name: "Mode: Manual (from your settings)" });
  expect(visibleText(pill)).toBe("Manual");
  expect(pill.textContent ?? "").not.toMatch(/\(from your settings\)/);
  expect(pill).toHaveAttribute("title", "Permission mode: Manual, from your agent settings");
  expect(describedBy(pill)).toContain("From your agent settings");
});

test("values_helpers", () => {
  expect(DEFAULT_ROW).toBe("default");
  expect(NOT_REPORTED).toBe("not reported");

  const rows = [defaultRow, bigRow, smallRow] as Rows;
  expect(modelName(rows, null)).toBeNull();
  expect(modelName(rows, "custom-test-id")).toBe("custom-test-id");
  expect(modelName([], "custom-test-id")).toBe("custom-test-id");
  expect(modelName(rows, "big")).toBe("Big 1");
  expect(modelName(rows, "small")).toBe("Small 1");
  expect(modelName(rows, "default")).toBe("Big 1");
  expect(modelName([defaultRow, smallRow] as Rows, "default")).toBe("m-big-1");

  const bare = { ...defaultRow, resolvedModel: undefined };
  expect(modelName([bare, smallRow] as Rows, "default")).toBe("Default (recommended)");
  const unresolvedOther = { ...smallRow, resolvedModel: "" };
  const emptyDefault = { ...defaultRow, resolvedModel: "" };
  expect(modelName([emptyDefault, unresolvedOther] as Rows, "default")).not.toBe("Small 1");

  expect(effortName("low")).toBe("Low");
  expect(effortName("medium")).toBe("Medium");
  expect(effortName("high")).toBe("High");
  expect(effortName("xhigh")).toBe("Extra high");
  expect(effortName("max")).toBe("Max");
  expect(effortName("turbo")).toBe("Turbo");
});
