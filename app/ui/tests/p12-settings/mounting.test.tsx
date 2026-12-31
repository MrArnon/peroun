import "@testing-library/jest-dom/vitest";
import { act, cleanup, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import { body, click, expectFolded, IDS, KEY, NAMES, renderSettings, toggle } from "./helpers";

// The real slots, wrapped so a test sees when their modules load and when they draw.
const seen = vi.hoisted(() => ({ agentLoads: 0, agentRenders: 0, langLoads: 0, langRenders: 0 }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/AgentSettings", async (importOriginal) => {
  seen.agentLoads++;
  const mod = await importOriginal<Record<string, unknown>>();
  const Real = (mod.default ?? mod.AgentSettings) as ComponentType;
  const AgentSettings = () => {
    seen.agentRenders++;
    return <Real />;
  };
  return { ...mod, AgentSettings, default: AgentSettings };
});
vi.mock("../../src/editor/lsp/LanguageSettings", async (importOriginal) => {
  seen.langLoads++;
  const mod = await importOriginal<Record<string, unknown>>();
  const Real = (mod.default ?? mod.LanguageSettings) as ComponentType;
  const LanguageSettings = () => {
    seen.langRenders++;
    return <Real />;
  };
  return { ...mod, LanguageSettings, default: LanguageSettings };
});
await import("../../src/api");

beforeEach(() => {
  vi.resetModules();
  Object.assign(seen, { agentLoads: 0, agentRenders: 0, langLoads: 0, langRenders: 0 });
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Object.defineProperty(Element.prototype, "scrollIntoView", {
    configurable: true,
    writable: true,
    value: vi.fn(),
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const settle = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 100));
  });

test("an_unopened_body_is_not_rendered", async () => {
  localStorage.setItem(KEY, JSON.stringify(IDS));
  await renderSettings();
  await settle();
  expectFolded(NAMES);
  for (const name of NAMES) expect(body(name), name).toBeInTheDocument();
  expect(seen.agentLoads, "the agent slot's module is not requested").toBe(0);
  expect(seen.agentRenders).toBe(0);
  expect(seen.langLoads, "the language slot's module is not requested").toBe(0);
  expect(seen.langRenders).toBe(0);
  expect(document.querySelector(".agent-settings")).toBeNull();

  click(toggle("Agents"));
  await waitFor(() => expect(seen.agentRenders).toBeGreaterThan(0));
  await waitFor(() => expect(document.querySelector(".agent-settings")).not.toBeNull());
  expect(seen.langLoads).toBe(0);
  expect(seen.langRenders).toBe(0);
});

test("an_opened_body_stays_mounted", async () => {
  const { container } = await renderSettings();
  await waitFor(() => expect(container.querySelector(".profiles-panel")).not.toBeNull());
  const panel = container.querySelector(".profiles-panel") as HTMLElement;

  click(toggle("Connections"));
  expectFolded(["Connections"]);
  await settle();
  expect(container.querySelector(".profiles-panel")).toBe(panel);
  expect(panel.isConnected).toBe(true);
  expect(body("Connections").contains(panel)).toBe(true);
  expect(body("Connections").hidden).toBe(true);

  click(toggle("Connections"));
  expect(container.querySelector(".profiles-panel")).toBe(panel);
  expect(body("Connections").hidden).toBe(false);

  // A lazy slot opened once stays mounted while folded, too.
  await waitFor(() => expect(seen.agentRenders).toBeGreaterThan(0));
  await waitFor(() => expect(container.querySelector(".agent-settings")).not.toBeNull());
  const agents = container.querySelector(".agent-settings") as HTMLElement;
  click(toggle("Agents"));
  await settle();
  expect(container.querySelector(".agent-settings")).toBe(agents);
  expect(body("Agents").contains(agents)).toBe(true);
  expect(body("Agents").hidden).toBe(true);
});

test("headings_keep_their_names", async () => {
  const { container } = await renderSettings();
  await waitFor(() => expect(seen.agentRenders).toBeGreaterThan(0));
  await waitFor(() => expect(seen.langRenders).toBeGreaterThan(0));
  await waitFor(() => expect(container.querySelector(".agent-settings")).not.toBeNull());
  await settle();
  expect(screen.getAllByRole("heading", { name: "Agents" })).toHaveLength(1);
  expect(screen.getAllByRole("heading", { name: "Language servers" })).toHaveLength(1);
  expect(screen.getByRole("heading", { name: "Agents" })).toBeInTheDocument();
  expect(screen.getByRole("heading", { name: "Language servers" })).toBeInTheDocument();
  expect(container.querySelector(".agent-settings")?.querySelector("h3")).toBeNull();
});
