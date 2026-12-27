import { act, cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  agentsApi,
  api,
  CUSTOM,
  DESCRIPTION,
  deferred,
  follows,
  innermost,
  list,
  ROW_A,
  ROW_B,
  renderSettings,
  report,
  resetMocks,
  tableRow,
  waitShown,
} from "./harness";

vi.mock("../../src/agents/agentsApi", async () => (await import("./harness")).agentsApiMock());
vi.mock("../../src/api", async (importOriginal) =>
  (await import("./harness")).apiMock(importOriginal as () => Promise<Record<string, unknown>>),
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

const CHOSEN = "/fake/chosen/fake-alpha";

test("choose_program_and_use_the_default", async () => {
  await renderSettings();
  expect(within(tableRow(ROW_A)).queryByRole("button", { name: "Use the default" })).toBeNull();

  agentsApi.agentsPickProgram.mockResolvedValueOnce(CHOSEN);
  api.agentsList.mockResolvedValue(list([{ ...ROW_A, chosen: CHOSEN }, ROW_B, CUSTOM]));
  await click(tableRow(ROW_A), "Choose program…");
  expect(agentsApi.agentsPickProgram).toHaveBeenCalledWith("fake-alpha");
  await waitFor(() => expect(api.agentsList).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(tableRow(ROW_A).textContent).toContain(CHOSEN));
  const useDefault = within(tableRow(ROW_A)).getByRole("button", { name: "Use the default" });

  agentsApi.agentsClearProgram.mockResolvedValueOnce(undefined);
  api.agentsList.mockResolvedValue(list([ROW_A, ROW_B, CUSTOM]));
  await act(async () => fireEvent.click(useDefault));
  expect(agentsApi.agentsClearProgram).toHaveBeenCalledWith("fake-alpha");
  await waitFor(() => expect(api.agentsList).toHaveBeenCalledTimes(3));
  await waitFor(() =>
    expect(within(tableRow(ROW_A)).queryByRole("button", { name: "Use the default" })).toBeNull(),
  );
  expect(tableRow(ROW_A).textContent).not.toContain(CHOSEN);

  const before = tableRow(ROW_B).textContent;
  agentsApi.agentsPickProgram.mockResolvedValueOnce(null);
  await click(tableRow(ROW_B), "Choose program…");
  expect(agentsApi.agentsPickProgram).toHaveBeenLastCalledWith("fake-beta");
  await waitFor(() =>
    expect(within(tableRow(ROW_B)).getByRole("button", { name: "Choose program…" })).toBeEnabled(),
  );
  expect(tableRow(ROW_B).textContent).toBe(before);
  expect(within(tableRow(ROW_B)).queryByRole("button", { name: "Use the default" })).toBeNull();
  expect(agentsApi.agentsClearProgram).toHaveBeenCalledTimes(1);
});

test("check_shows_the_description", async () => {
  await renderSettings();
  agentsApi.agentsDescribe.mockResolvedValueOnce(DESCRIPTION);
  await click(tableRow(ROW_A), "Check");
  expect(agentsApi.agentsDescribe).toHaveBeenCalledWith("fake-alpha");
  await waitShown("Fake Agent Program");

  const shown = document.body.textContent ?? "";
  expect(shown).toContain("0.0.1-fake");
  expect(shown).toMatch(/protocol version\W*1\b/i);
  expect(shown).toMatch(/Loads sessions\W*yes/i);
  expect(shown).toMatch(/Lists sessions\W*no/i);
  expect(shown).toMatch(/Resumes sessions\W*yes/i);
  expect(shown).toMatch(/Takes images\W*no/i);
  expect(shown).toContain("Fake sign-in method");
  expect(shown).toContain("Fake key method");
  expect(follows(innermost(ROW_A.name), innermost("Fake Agent Program"))).toBe(true);
});

test("forget_drops_consent", async () => {
  await renderSettings();
  expect(within(tableRow(ROW_B)).queryByRole("button", { name: "Forget" })).toBeNull();
  agentsApi.agentsForget.mockResolvedValueOnce(undefined);
  api.agentsList.mockResolvedValue(list([{ ...ROW_A, consented: false }, ROW_B, CUSTOM]));
  await click(tableRow(ROW_A), "Forget");
  expect(agentsApi.agentsForget).toHaveBeenCalledWith("fake-alpha");
  await waitFor(() => expect(api.agentsList).toHaveBeenCalledTimes(2));
  await waitFor(() =>
    expect(within(tableRow(ROW_A)).queryByRole("button", { name: "Forget" })).toBeNull(),
  );
});

test("read_sessions_reports_the_count", async () => {
  await renderSettings();
  expect(within(tableRow(ROW_B)).queryByRole("button", { name: "Read sessions" })).toBeNull();

  api.agentsRefreshHistory.mockResolvedValueOnce(report({ count: 7 }));
  await click(tableRow(ROW_A), "Read sessions");
  expect(api.agentsRefreshHistory).toHaveBeenCalledWith("fake-alpha");
  await waitShown("7 sessions");

  api.agentsRefreshHistory.mockResolvedValueOnce(report({ supported: false }));
  await waitFor(() =>
    expect(within(tableRow(ROW_A)).getByRole("button", { name: "Read sessions" })).toBeEnabled(),
  );
  await click(tableRow(ROW_A), "Read sessions");
  await waitShown("This agent does not list its sessions");
  expect(api.agentsRefreshHistory).toHaveBeenCalledTimes(2);
});

test("errors_show_inline", async () => {
  await renderSettings();
  const failure = deferred<never>();
  agentsApi.agentsDescribe.mockReturnValueOnce(failure.promise);
  await click(tableRow(ROW_A), "Check");
  await waitFor(() =>
    expect(within(tableRow(ROW_A)).getByRole("button", { name: "Check" })).toBeDisabled(),
  );
  await act(async () => failure.reject("fake failure: <img src=x>\u202E no answer"));
  await waitShown("fake failure: <img src=x><U+202E> no answer");
  const message = innermost("fake failure: <img src=x><U+202E> no answer");
  expect(document.querySelector("img")).toBeNull();
  expect(follows(innermost(ROW_A.name), message)).toBe(true);
  expect(follows(message, innermost(ROW_B.name))).toBe(true);
  expect(within(tableRow(ROW_A)).getByRole("button", { name: "Check" })).toBeEnabled();

  agentsApi.agentsPickProgram.mockRejectedValueOnce("fake failure: the picker broke");
  await click(tableRow(ROW_B), "Choose program…");
  await waitShown("fake failure: the picker broke");
  const second = innermost("fake failure: the picker broke");
  expect(follows(innermost(ROW_B.name), second)).toBe(true);
  expect(follows(second, innermost(CUSTOM.name))).toBe(true);
  expect(within(tableRow(ROW_B)).getByRole("button", { name: "Choose program…" })).toBeEnabled();
});
