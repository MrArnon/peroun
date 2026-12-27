import { act, cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  agentsApi,
  api,
  CUSTOM,
  DESCRIPTION,
  list,
  ROW_A,
  ROW_B,
  renderSettings,
  report,
  resetMocks,
  tableRow,
} from "./harness";

vi.mock("../../src/agents/agentsApi", async () => (await import("./harness")).agentsApiMock());
vi.mock("../../src/api", async (importOriginal) =>
  (await import("./harness")).apiMock(importOriginal as () => Promise<Record<string, unknown>>),
);
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(() => new Promise(() => {})),
}));

const UNCONSENTED = { ...ROW_A, consented: false };

beforeEach(() => resetMocks([UNCONSENTED, ROW_B, CUSTOM]));
afterEach(cleanup);

const forgetOf = () => within(tableRow(ROW_A)).queryByRole("button", { name: "Forget" });
const press = async (name: string) => {
  const button = within(tableRow(ROW_A)).getByRole("button", { name });
  button.focus();
  await act(async () => fireEvent.click(button));
};

test("check_reloads_so_consent_shows_forget", async () => {
  await renderSettings();
  expect(forgetOf()).toBeNull();
  agentsApi.agentsDescribe.mockResolvedValueOnce(DESCRIPTION);
  api.agentsList.mockResolvedValue(list([ROW_A, ROW_B, CUSTOM]));
  await press("Check");
  await waitFor(() => expect(api.agentsList).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(forgetOf()).not.toBeNull());
});

test("read_sessions_reloads_so_consent_shows_forget", async () => {
  await renderSettings();
  api.agentsRefreshHistory.mockResolvedValueOnce(report({ count: 3 }));
  api.agentsList.mockResolvedValue(list([ROW_A, ROW_B, CUSTOM]));
  await press("Read sessions");
  await waitFor(() => expect(forgetOf()).not.toBeNull());
  expect(tableRow(ROW_A).textContent).toContain("3 sessions");
});

test("focus_moves_to_check_when_the_pressed_button_goes", async () => {
  resetMocks([ROW_A, ROW_B, CUSTOM]);
  await renderSettings();
  agentsApi.agentsForget.mockResolvedValueOnce(undefined);
  api.agentsList.mockResolvedValue(list([UNCONSENTED, ROW_B, CUSTOM]));
  await press("Forget");
  await waitFor(() => expect(forgetOf()).toBeNull());
  await waitFor(() =>
    expect(document.activeElement).toBe(
      within(tableRow(ROW_A)).getByRole("button", { name: "Check" }),
    ),
  );
});

test("focus_stays_on_a_pressed_button_that_stays", async () => {
  await renderSettings();
  agentsApi.agentsDescribe.mockResolvedValueOnce(DESCRIPTION);
  await press("Check");
  await waitFor(() => expect(api.agentsList).toHaveBeenCalledTimes(2));
  const check = within(tableRow(ROW_A)).getByRole("button", { name: "Check" });
  await waitFor(() => expect(check).toBeEnabled());
  expect(document.activeElement).toBe(check);
});
