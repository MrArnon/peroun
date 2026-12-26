import { cleanup, fireEvent, render, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import {
  AGENT_KEY,
  agentList,
  agentSelect,
  CUSTOM,
  connectionSelect,
  dialogText,
  FOUND_ONE,
  FOUND_UNCONSENTED,
  installAgentMocks,
  lastStart,
  MISSING,
  modeSelect,
  openNewSession,
  startFrom,
} from "./fixtures";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const CONNECTION_LINE =
  "Only the default agent uses connection profiles; this agent uses its own configuration";
const MODE_LINE = "This agent offers its own modes in the chat";
const HELP_LINE = "The program this session runs. Settings → Agents lists them.";

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  installAgentMocks();
  mocks.knownRepos.mockResolvedValue(["/work/alpha", "/work/beta"]);
  mocks.profilesList.mockResolvedValue([
    { id: "inherit", name: "Use my settings" },
    { id: "p1", name: "Fake gateway" },
  ]);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const choose = (dialog: HTMLElement, id: string) =>
  fireEvent.change(agentSelect(dialog), { target: { value: id } });

const precedes = (a: HTMLElement, b: HTMLElement) =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

test("dialog_lists_default_found_custom_and_missing_agents", async () => {
  await renderApp();
  const dialog = await openNewSession();
  const options = within(agentSelect(dialog)).getAllByRole("option") as HTMLOptionElement[];
  expect(options.map((o) => o.textContent?.trim())).toEqual([
    "Default agent",
    FOUND_ONE.name,
    FOUND_UNCONSENTED.name,
    CUSTOM.name,
    `${MISSING.command} (not found)`,
  ]);
  expect(options.slice(0, 4).map((o) => o.value)).toEqual([
    "",
    FOUND_ONE.id,
    FOUND_UNCONSENTED.id,
    CUSTOM.id,
  ]);
  expect(agentSelect(dialog)).toHaveValue("");
  expect(precedes(agentSelect(dialog), connectionSelect(dialog))).toBe(true);
  expect(dialogText(dialog)).toContain(HELP_LINE);
  expect(mocks.agentsList).toHaveBeenCalled();
});

test("missing_agents_are_disabled", async () => {
  await renderApp();
  const dialog = await openNewSession();
  const missing = within(agentSelect(dialog)).getByRole("option", {
    name: `${MISSING.command} (not found)`,
  }) as HTMLOptionElement;
  expect(missing.disabled).toBe(true);
  for (const name of ["Default agent", FOUND_ONE.name, FOUND_UNCONSENTED.name, CUSTOM.name]) {
    const option = within(agentSelect(dialog)).getByRole("option", { name }) as HTMLOptionElement;
    expect(option.disabled).toBe(false);
  }
});

test("choice_is_remembered", async () => {
  await renderApp();
  const first = await openNewSession();
  choose(first, FOUND_ONE.id);
  await startFrom(first, 1);
  cleanup();

  await renderApp();
  const again = await openNewSession();
  await waitFor(() => expect(agentSelect(again)).toHaveValue(FOUND_ONE.id));
  cleanup();

  mocks.agentsList.mockResolvedValue(
    agentList([{ ...FOUND_ONE, found: null }, MISSING, FOUND_UNCONSENTED, CUSTOM]),
  );
  await renderApp();
  const gone = await openNewSession(`${FOUND_ONE.command} (not found)`);
  expect(agentSelect(gone)).toHaveValue("");
  cleanup();

  mocks.agentsList.mockResolvedValue(agentList());
  const getItem = Storage.prototype.getItem;
  const setItem = Storage.prototype.setItem;
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(function (this: Storage, key) {
    if (key === AGENT_KEY) throw new Error("storage unavailable (fake)");
    return getItem.call(this, key);
  });
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, key, value) {
    if (key === AGENT_KEY) throw new Error("storage unavailable (fake)");
    setItem.call(this, key, value);
  });
  await renderApp();
  const guarded = await openNewSession();
  expect(agentSelect(guarded)).toHaveValue("");
  choose(guarded, FOUND_ONE.id);
  await startFrom(guarded, 2);
  expect(lastStart().agentId).toBe(FOUND_ONE.id);
});

test("other_agents_disable_the_connection", async () => {
  await renderApp();
  const dialog = await openNewSession();
  expect(connectionSelect(dialog)).toBeEnabled();
  expect(dialogText(dialog)).not.toContain(CONNECTION_LINE);

  choose(dialog, FOUND_ONE.id);
  await waitFor(() => expect(connectionSelect(dialog)).toBeDisabled());
  expect(connectionSelect(dialog)).toHaveDisplayValue("Use my settings");
  expect(dialogText(dialog)).toContain(CONNECTION_LINE);

  choose(dialog, CUSTOM.id);
  await waitFor(() => expect(connectionSelect(dialog)).toBeDisabled());

  choose(dialog, "");
  await waitFor(() => expect(connectionSelect(dialog)).toBeEnabled());
  expect(dialogText(dialog)).not.toContain(CONNECTION_LINE);
});

test("other_agents_disable_the_permission_mode", async () => {
  localStorage.setItem("peroun.defaultMode", "plan");
  await renderApp();
  const dialog = await openNewSession();
  await waitFor(() => expect(modeSelect(dialog)).toHaveValue("plan"));
  expect(modeSelect(dialog)).toBeEnabled();
  expect(dialogText(dialog)).not.toContain(MODE_LINE);

  choose(dialog, FOUND_ONE.id);
  await waitFor(() => expect(modeSelect(dialog)).toBeDisabled());
  expect(modeSelect(dialog)).not.toHaveValue("plan");
  expect(dialogText(dialog)).toContain(MODE_LINE);

  choose(dialog, "");
  await waitFor(() => expect(modeSelect(dialog)).toBeEnabled());
  expect(modeSelect(dialog)).toHaveValue("plan");
  expect(dialogText(dialog)).not.toContain(MODE_LINE);
});

test("start_sends_the_agent_id", async () => {
  localStorage.setItem("peroun.defaultMode", "plan");
  await renderApp();
  const dialog = await openNewSession();
  fireEvent.change(connectionSelect(dialog), { target: { value: "p1" } });
  choose(dialog, FOUND_ONE.id);
  await startFrom(dialog, 1);
  const withAgent = lastStart();
  expect(withAgent.agentId).toBe(FOUND_ONE.id);
  expect("profileId" in withAgent).toBe(false);
  expect("permissionMode" in withAgent).toBe(false);
  cleanup();

  await renderApp();
  const next = await openNewSession();
  choose(next, "");
  await startFrom(next, 2);
  const plain = lastStart();
  expect(plain.agentId == null).toBe(true);
  expect(plain.permissionMode).toBe("plan");
});
