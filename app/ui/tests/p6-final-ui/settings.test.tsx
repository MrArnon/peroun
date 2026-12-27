import { act, cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentList } from "../../src/api";
import {
  agentsApi,
  api,
  CUSTOM,
  DESCRIPTION,
  deferred,
  list,
  ROW_A,
  ROW_B,
  renderSettings,
  resetMocks,
  tableRow,
  waitShown,
} from "../agent-settings/harness";

vi.mock("../../src/agents/agentsApi", async () =>
  (await import("../agent-settings/harness")).agentsApiMock(),
);
vi.mock("../../src/api", async (importOriginal) =>
  (await import("../agent-settings/harness")).apiMock(
    importOriginal as () => Promise<Record<string, unknown>>,
  ),
);
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(() => new Promise(() => {})),
}));

beforeEach(() => resetMocks());
afterEach(cleanup);

const click = async (row: HTMLElement, name: string) => {
  await act(async () => fireEvent.click(within(row).getByRole("button", { name })));
};

test("check_shows_whether_the_agent_closes_sessions", async () => {
  await renderSettings();
  agentsApi.agentsDescribe.mockResolvedValueOnce({ ...DESCRIPTION, closeSession: true });
  await click(tableRow(ROW_A), "Check");
  await waitShown("Fake Agent Program");
  expect(document.body.textContent).toMatch(/Closes sessions\W*yes/i);
});

test("an_older_list_answer_never_replaces_a_newer_one", async () => {
  await renderSettings();
  const old = deferred<AgentList>();
  api.agentsList
    .mockReturnValueOnce(old.promise)
    .mockResolvedValueOnce(list([{ ...ROW_A, chosen: "/fake/new" }, ROW_B, CUSTOM]));
  agentsApi.agentsPickProgram.mockResolvedValue("/fake/picked");
  await click(tableRow(ROW_A), "Choose program…");
  await waitFor(() => expect(api.agentsList).toHaveBeenCalledTimes(2));
  await click(tableRow(ROW_B), "Choose program…");
  await waitFor(() => expect(api.agentsList).toHaveBeenCalledTimes(3));
  await waitFor(() => expect(tableRow(ROW_A).textContent).toContain("/fake/new"));
  await act(async () => old.resolve(list([{ ...ROW_A, chosen: "/fake/old" }, ROW_B, CUSTOM])));
  expect(tableRow(ROW_A).textContent).toContain("/fake/new");
  expect(tableRow(ROW_A).textContent).not.toContain("/fake/old");
});
