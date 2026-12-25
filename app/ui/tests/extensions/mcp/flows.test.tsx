import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../../workspace/helpers";
import {
  details,
  ext,
  freshFolder,
  jobResults,
  listResult,
  resetExtApi,
  server,
  toastMessages,
} from "./mocks";
import { checkNow, openDetails, openMenu, renderPanel, rowOf, waitForRow } from "./render";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./mocks")).createExtApiMock());

type JobCb = (e: Record<string, unknown>) => void;
let jobEvent: JobCb | null = null;

beforeEach(() => {
  resetApi();
  resetExtApi();
  jobEvent = null;
  ext.onExtJob = vi.fn((cb: JobCb) => {
    jobEvent = cb;
    return () => {};
  });
});

afterEach(() => {
  cleanup();
});

test("timed check results fill the watched folder", async () => {
  const folder = freshFolder();
  renderPanel({ folder });
  await waitFor(() => expect(ext.extHealthWatch).toHaveBeenLastCalledWith(true, folder));
  expect(screen.getByText(/Not checked yet/)).toBeInTheDocument();
  act(() => {
    jobEvent?.({
      jobId: "timed-1",
      kind: "mcpList",
      state: "done",
      result: { servers: [server("srv-timed", "connected")], checkedAtMs: Date.now() },
      error: null,
    });
  });
  await waitForRow("srv-timed");
  expect(ext.extMcpList).not.toHaveBeenCalled();
});

test("a check's own job event is not applied twice", async () => {
  const folder = freshFolder();
  jobResults.set("job-list", listResult([server("srv-a", "connected")]));
  renderPanel({ folder });
  await checkNow("srv-a");
  act(() => {
    jobEvent?.({
      jobId: "job-list",
      kind: "mcpList",
      state: "done",
      result: { servers: [], checkedAtMs: Date.now() },
      error: null,
    });
  });
  expect(rowOf("srv-a")).toBeDefined();
});

test("remove from the row menu asks, then sends the row's scope without reading it", async () => {
  const folder = freshFolder();
  jobResults.set(
    "job-list",
    listResult([server("srv-gone", "connected", { scope: "local", inKeychain: true })]),
  );
  const panel = renderPanel({ folder });
  await checkNow("srv-gone");
  const menu = await openMenu("srv-gone");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Remove…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-gone?" });
  expect(dialog).toHaveTextContent("Sessions started after this will not have it.");
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  await waitFor(() =>
    expect(ext.extMcpRemove).toHaveBeenCalledWith("srv-gone", "local", folder, true),
  );
  await waitFor(() => expect(toastMessages(panel.toast)).toContain("Removed srv-gone"));
  expect(ext.extMcpGet).not.toHaveBeenCalled();
  expect(screen.getByRole("list", { name: "MCP servers" }).textContent).not.toContain("srv-gone");
  expect(screen.getByRole("button", { name: "Add server" })).toHaveFocus();
});

test("remove without a known scope reads the details first", async () => {
  const folder = freshFolder();
  jobResults.set("job-list", listResult([server("srv-vague", "connected")]));
  jobResults.set("job-get:srv-vague", {
    ok: true,
    result: details("srv-vague", { scope: "project", inKeychain: false }),
  });
  renderPanel({ folder });
  await checkNow("srv-vague");
  const menu = await openMenu("srv-vague");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Remove…" }));
  await screen.findByRole("heading", { name: "srv-vague" });
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-vague?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  await waitFor(() =>
    expect(ext.extMcpRemove).toHaveBeenCalledWith("srv-vague", "project", folder, false),
  );
  await waitFor(() =>
    expect(screen.getByRole("list", { name: "MCP servers" })).toBeEmptyDOMElement(),
  );
});

test("health arguments are saved one per line", async () => {
  const folder = freshFolder();
  ext.extHealthSettings.mockResolvedValue({
    intervalMinutes: 0,
    commands: { "srv-a": { program: "/opt/checks/check-a", args: [] } },
  });
  jobResults.set("job-list", listResult([server("srv-a", "connected")]));
  renderPanel({ folder });
  await checkNow("srv-a");
  await openDetails("srv-a");
  fireEvent.click(await screen.findByRole("button", { name: "Arguments…" }));
  const box = screen.getByRole("textbox", { name: "Arguments, one per line" });
  fireEvent.change(box, { target: { value: "--quick\r\n--json\n\n" } });
  fireEvent.click(screen.getByRole("button", { name: "Save arguments" }));
  await waitFor(() =>
    expect(ext.extHealthSetArgs).toHaveBeenCalledWith("srv-a", ["--quick", "--json"]),
  );
  await waitFor(() =>
    expect(document.body.textContent).toContain("/opt/checks/check-a --quick --json"),
  );
});
