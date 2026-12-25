import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { McpLive } from "../../../src/agent-types";
import { live, mocks, resetApi } from "../../workspace/helpers";
import {
  details,
  ext,
  freshFolder,
  jobResults,
  listResult,
  liveByKey,
  liveRow,
  resetExtApi,
  type ServerRow,
  server,
  toastMessages,
} from "./mocks";
import { checkNow, findRow, openDetails, openMenu, renderPanel, rowOf, waitForRow } from "./render";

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

const timedList = (jobId: string, state: string, servers: ServerRow[] = []) =>
  act(() => {
    jobEvent?.({
      jobId,
      kind: "mcpList",
      state,
      result: state === "done" ? { servers, checkedAtMs: Date.now() } : null,
      error: null,
    });
  });

test("timed check results fill the watched folder", async () => {
  const folder = freshFolder();
  renderPanel({ folder });
  await waitFor(() => expect(ext.extHealthWatch).toHaveBeenLastCalledWith(true, folder));
  expect(screen.getByText(/Not checked yet/)).toBeInTheDocument();
  timedList("timed-1", "queued");
  timedList("timed-1", "running");
  timedList("timed-1", "done", [server("srv-timed", "connected")]);
  await waitForRow("srv-timed");
  expect(ext.extMcpList).not.toHaveBeenCalled();
});

test("a timed check keeps the folder it was queued for", async () => {
  const first = freshFolder("first");
  const second = freshFolder("second");
  const panel = renderPanel({ folder: first });
  await waitFor(() => expect(ext.extHealthWatch).toHaveBeenLastCalledWith(true, first));
  timedList("timed-2", "queued");
  panel.update({ folder: second });
  await waitFor(() => expect(ext.extHealthWatch).toHaveBeenLastCalledWith(true, second));
  timedList("timed-2", "done", [server("srv-first", "connected")]);
  expect(screen.getByText(/Not checked yet/)).toBeInTheDocument();
  expect(screen.queryByText("Checked just now")).toBeNull();
  expect(findRow("srv-first")).toBeUndefined();
  panel.update({ folder: first });
  await waitForRow("srv-first");
  expect(screen.getByText("Checked just now")).toBeInTheDocument();
});

test("a timed result whose queueing was not seen is dropped", async () => {
  const folder = freshFolder();
  renderPanel({ folder });
  await waitFor(() => expect(ext.extHealthWatch).toHaveBeenLastCalledWith(true, folder));
  timedList("timed-3", "done", [server("srv-unseen", "connected")]);
  expect(screen.getByText(/Not checked yet/)).toBeInTheDocument();
  expect(findRow("srv-unseen")).toBeUndefined();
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

test("remove from the row menu asks, then sends no scope and never reads the server", async () => {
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
    expect(ext.extMcpRemove).toHaveBeenCalledWith("srv-gone", null, folder, true),
  );
  await waitFor(() => expect(toastMessages(panel.toast)).toContain("Removed srv-gone"));
  expect(ext.extMcpGet).not.toHaveBeenCalled();
  expect(screen.getByRole("list", { name: "MCP servers" }).textContent).not.toContain("srv-gone");
  expect(screen.getByRole("button", { name: "Add server" })).toHaveFocus();
});

test("remove from a row with no known scope sends none and never reads the server", async () => {
  const folder = freshFolder();
  jobResults.set(
    "job-list",
    listResult([server("srv-vague", "connected", { scope: null, inKeychain: true })]),
  );
  renderPanel({ folder });
  await checkNow("srv-vague");
  const menu = await openMenu("srv-vague");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Remove…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-vague?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  await waitFor(() =>
    expect(ext.extMcpRemove).toHaveBeenCalledWith("srv-vague", null, folder, true),
  );
  await waitFor(() =>
    expect(screen.getByRole("list", { name: "MCP servers" })).toBeEmptyDOMElement(),
  );
  expect(ext.extMcpGet).not.toHaveBeenCalled();
  expect(screen.queryByRole("heading", { name: "srv-vague" })).toBeNull();
});

test("a server in several scopes says so on its row and offers its details", async () => {
  const folder = freshFolder();
  const message =
    "This server is set up in more than one scope. Open its details to choose which to remove.";
  jobResults.set("job-list", listResult([server("srv-twice", "connected")]));
  jobResults.set("job-remove", { ok: false, error: { code: "manyScopes", message } });
  const panel = renderPanel({ folder });
  await checkNow("srv-twice");
  const menu = await openMenu("srv-twice");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Remove…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-twice?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  const alert = await within(rowOf("srv-twice")).findByRole("alert");
  expect(alert).toHaveTextContent(message);
  expect(toastMessages(panel.toast)).not.toContain(message);
  expect(ext.extMcpGet).not.toHaveBeenCalled();
  const open = within(alert).getByRole("button", { name: "Open details" });
  expect(open).toHaveFocus();
  fireEvent.click(open);
  await screen.findByRole("heading", { name: "srv-twice" });
  await waitFor(() => expect(ext.extMcpGet).toHaveBeenCalledWith("srv-twice", folder));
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
  ext.extHealthSettings.mockResolvedValue({
    intervalMinutes: 0,
    commands: { "srv-a": { program: "/opt/checks/check-a", args: ["--quick", "--json"] } },
  });
  fireEvent.click(screen.getByRole("button", { name: "Save arguments" }));
  await waitFor(() =>
    expect(ext.extHealthSetArgs).toHaveBeenCalledWith("srv-a", ["--quick", "--json"]),
  );
  await waitFor(() =>
    expect(document.body.textContent).toContain("/opt/checks/check-a --quick --json"),
  );
});

test.each([
  [
    "left",
    "Removed MCP server srv-kept. Peroun has no record of this server's saved values, so they were left in the keychain.",
  ],
  [
    "notDeleted",
    "Removed MCP server srv-kept. Peroun could not delete this server's saved values from the keychain.",
  ],
])("remove shows the core's keychain note (%s)", async (keychain, message) => {
  const folder = freshFolder();
  jobResults.set(
    "job-list",
    listResult([server("srv-kept", "connected", { scope: "user", inKeychain: true })]),
  );
  jobResults.set("job-remove", { ok: true, result: { message, keychain } });
  const panel = renderPanel({ folder });
  await checkNow("srv-kept");
  const menu = await openMenu("srv-kept");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Remove…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-kept?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  await waitFor(() => expect(toastMessages(panel.toast)).toContain(message));
  expect(toastMessages(panel.toast)).not.toContain("Removed srv-kept");
  expect(panel.toast).toHaveBeenCalledWith(message, "error");
});

test("remove follows the core's codes, not its words", async () => {
  const folder = freshFolder();
  const words = "Removed srv-word; the keychain was not involved.";
  jobResults.set("job-list", listResult([server("srv-word", "connected", { scope: "user" })]));
  jobResults.set("job-remove", { ok: true, result: { message: words } });
  const panel = renderPanel({ folder });
  await checkNow("srv-word");
  fireEvent.click(within(await openMenu("srv-word")).getByRole("menuitem", { name: "Remove…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-word?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  await waitFor(() => expect(panel.toast).toHaveBeenCalledWith(words, "info"));

  const many = "This server is set up in more than one scope, said as a plain failure.";
  jobResults.set("job-list", listResult([server("srv-plain", "connected")]));
  jobResults.set("job-remove", { ok: false, error: { code: "failed", message: many } });
  await checkNow("srv-plain");
  fireEvent.click(within(await openMenu("srv-plain")).getByRole("menuitem", { name: "Remove…" }));
  const again = await screen.findByRole("alertdialog", { name: "Remove srv-plain?" });
  fireEvent.click(within(again).getByRole("button", { name: "Remove" }));
  await waitFor(() => expect(panel.toast).toHaveBeenCalledWith(many, "error"));
  expect(within(rowOf("srv-plain")).queryByRole("alert")).toBeNull();
});

test("a removed server's health command is removed too", async () => {
  const folder = freshFolder();
  jobResults.set("job-list", listResult([server("srv-done", "connected", { scope: "user" })]));
  renderPanel({ folder });
  await checkNow("srv-done");
  const menu = await openMenu("srv-done");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Remove…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-done?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  await waitFor(() => expect(ext.extHealthRemove).toHaveBeenCalledWith("srv-done"));
});

test("a failed remove keeps the health command", async () => {
  const folder = freshFolder();
  jobResults.set("job-list", listResult([server("srv-stays", "connected", { scope: "user" })]));
  jobResults.set("job-remove", { ok: false, error: { code: "failed", message: "No luck." } });
  const panel = renderPanel({ folder });
  await checkNow("srv-stays");
  const menu = await openMenu("srv-stays");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Remove…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-stays?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  await waitFor(() => expect(toastMessages(panel.toast)).toContain("No luck."));
  expect(ext.extHealthRemove).not.toHaveBeenCalled();
});

test("a folder change drops an open remove and reads the details again", async () => {
  const first = freshFolder("first");
  const second = freshFolder("second");
  jobResults.set("job-list", listResult([server("srv-here", "connected")]));
  jobResults.set("job-get:srv-here", {
    ok: true,
    result: details("srv-here", { scope: "local", inKeychain: true }),
  });
  const panel = renderPanel({ folder: first });
  await checkNow("srv-here");
  await openDetails("srv-here");
  await waitFor(() => expect(ext.extMcpGet).toHaveBeenCalledWith("srv-here", first));
  fireEvent.click(await screen.findByRole("button", { name: "Remove server…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-here?" });
  panel.update({ folder: second });
  await waitFor(() => expect(ext.extMcpGet).toHaveBeenLastCalledWith("srv-here", second));
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(dialog).not.toBeInTheDocument();
  expect(ext.extMcpRemove).not.toHaveBeenCalled();
});

test("a session waiting on an approval the check reported shows Needs approval", async () => {
  const folder = freshFolder();
  mocks.agentList.mockResolvedValue([live("k1", folder, "ready")]);
  liveByKey.set("k1", [liveRow("srv-shared", "pending")]);
  jobResults.set("job-list", listResult([server("srv-shared", "needsApproval")]));
  renderPanel({ folder });
  await checkNow("srv-shared");
  await waitFor(() => expect(ext.agentMcpStatus).toHaveBeenCalledWith("k1"));
  const row = rowOf("srv-shared");
  expect(within(row).getAllByText("Needs approval").length).toBeGreaterThan(0);
  expect(row.textContent).not.toContain("Starting");
  expect(row.textContent).toContain("Approve it in a terminal session in this folder.");
});

test("a pending session still shows Starting when the check reported no approval", async () => {
  const folder = freshFolder();
  mocks.agentList.mockResolvedValue([live("k1", folder, "ready")]);
  liveByKey.set("k1", [liveRow("srv-slow", "pending")]);
  jobResults.set("job-list", listResult([server("srv-slow", "connected")]));
  renderPanel({ folder });
  await checkNow("srv-slow");
  await waitFor(() => expect(rowOf("srv-slow").textContent).toContain("Starting"));
});

test("a failed settings read falls back to Off and is tried again when shown", async () => {
  const folder = freshFolder();
  ext.extHealthSettings.mockRejectedValueOnce({ code: "failed", message: "unreadable" });
  const panel = renderPanel({ folder });
  const select = screen.getByRole("combobox", { name: "Automatic checks" });
  await waitFor(() => expect(select).toHaveDisplayValue("Off"));
  expect(select).toBeEnabled();
  expect(panel.toast).toHaveBeenCalledWith("Could not read the automatic checks setting.", "error");
  ext.extHealthSettings.mockResolvedValue({ intervalMinutes: 15, commands: {} });
  panel.update({ visible: false });
  panel.update({ visible: true });
  await waitFor(() => expect(select).toHaveDisplayValue("Every 15 minutes"));
  expect(ext.extHealthSettings).toHaveBeenCalledTimes(2);
});

test("a status this build does not know reads as Unknown", async () => {
  const folder = freshFolder();
  mocks.agentList.mockResolvedValue([live("k1", folder, "ready")]);
  const odd = { ...liveRow("srv-live", "connected"), status: "warming" } as unknown as McpLive;
  liveByKey.set("k1", [odd, liveRow("srv-live", "connected")]);
  jobResults.set(
    "job-list",
    listResult([
      server("srv-new", "brandNew" as ServerRow["status"]),
      server("srv-live", "connected"),
    ]),
  );
  jobResults.set("job-get:srv-new", {
    ok: true,
    result: details("srv-new", { status: "brandNew" as ServerRow["status"] }),
  });
  renderPanel({ folder });
  await checkNow("srv-new");
  expect(within(rowOf("srv-new")).getAllByText("Unknown").length).toBeGreaterThan(0);
  await waitFor(() => expect(rowOf("srv-live").textContent).toMatch(/in 2 open sessions/));
  expect(within(rowOf("srv-live")).getAllByText("Connected").length).toBeGreaterThan(0);
  await openDetails("srv-new");
  expect(screen.getAllByText("Unknown").length).toBeGreaterThan(0);
});

const maskedCommand = () => {
  ext.extHealthSettings.mockResolvedValue({
    intervalMinutes: 0,
    commands: { "srv-m": { program: "/opt/checks/check-m", args: ["--quick", "--token=•••"] } },
  });
  jobResults.set("job-list", listResult([server("srv-m", "connected")]));
};

test("masked health arguments are marked hidden and must be retyped before saving", async () => {
  maskedCommand();
  renderPanel({ folder: freshFolder() });
  await checkNow("srv-m");
  await openDetails("srv-m");
  await waitFor(() => expect(document.body.textContent).toContain("--token=••• (hidden)"));
  fireEvent.click(await screen.findByRole("button", { name: "Arguments…" }));
  const box = screen.getByRole("textbox", { name: "Arguments, one per line" });
  expect(box).toHaveAccessibleDescription(
    "Do not put secrets in the arguments. Saving needs each ••• typed again; these arguments are stored in clear.",
  );
  fireEvent.change(box, { target: { value: "--quick\n--json\n--token=•••" } });
  fireEvent.click(screen.getByRole("button", { name: "Save arguments" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Enter the hidden arguments again: replace each ••• with its value.",
  );
  expect(ext.extHealthSetArgs).not.toHaveBeenCalled();

  ext.extHealthSettings.mockResolvedValue({
    intervalMinutes: 0,
    commands: {
      "srv-m": { program: "/opt/checks/check-m", args: ["--quick", "--json", "--token=•••"] },
    },
  });
  fireEvent.change(box, { target: { value: "--quick\n--json\n--token=fake-pass-long" } });
  fireEvent.click(screen.getByRole("button", { name: "Save arguments" }));
  await waitFor(() =>
    expect(ext.extHealthSetArgs).toHaveBeenCalledWith("srv-m", [
      "--quick",
      "--json",
      "--token=fake-pass-long",
    ]),
  );
  await waitFor(() => expect(document.body.textContent).toContain("--json --token=••• (hidden)"));
  expect(document.body.textContent).not.toContain("fake-pass-long");
});

test("the core's refusal of hidden arguments is shown in the editor", async () => {
  maskedCommand();
  ext.extHealthSetArgs.mockRejectedValue({
    code: "invalidInput",
    message: "Enter the hidden arguments again",
  });
  const panel = renderPanel({ folder: freshFolder() });
  await checkNow("srv-m");
  await openDetails("srv-m");
  fireEvent.click(await screen.findByRole("button", { name: "Arguments…" }));
  const box = screen.getByRole("textbox", { name: "Arguments, one per line" });
  fireEvent.change(box, { target: { value: "--token=fake-pass-long" } });
  fireEvent.click(screen.getByRole("button", { name: "Save arguments" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Enter the hidden arguments again");
  expect(screen.getByRole("textbox", { name: "Arguments, one per line" })).toBeInTheDocument();
  expect(panel.toast).not.toHaveBeenCalledWith("Enter the hidden arguments again", "error");
});

const nameButton = (name: string) => within(rowOf(name)).getByRole("button", { name });

test("a failed row remove gives focus back to the row", async () => {
  const folder = freshFolder();
  jobResults.set("job-list", listResult([server("srv-stuck", "connected", { scope: "user" })]));
  jobResults.set("job-remove", { ok: false, error: { code: "failed", message: "No luck." } });
  const panel = renderPanel({ folder });
  await checkNow("srv-stuck");
  fireEvent.click(within(await openMenu("srv-stuck")).getByRole("menuitem", { name: "Remove…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-stuck?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  await waitFor(() => expect(panel.toast).toHaveBeenCalledWith("No luck.", "error"));
  await waitFor(() => expect(nameButton("srv-stuck")).toHaveFocus());
});

test("the several-scopes row alert can be dismissed", async () => {
  const folder = freshFolder();
  const message = "This server is set up in more than one scope.";
  jobResults.set("job-list", listResult([server("srv-two", "connected")]));
  jobResults.set("job-remove", { ok: false, error: { code: "manyScopes", message } });
  renderPanel({ folder });
  await checkNow("srv-two");
  fireEvent.click(within(await openMenu("srv-two")).getByRole("menuitem", { name: "Remove…" }));
  const dialog = await screen.findByRole("alertdialog", { name: "Remove srv-two?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  const alert = await within(rowOf("srv-two")).findByRole("alert");
  fireEvent.click(within(alert).getByRole("button", { name: "Dismiss" }));
  await waitFor(() => expect(within(rowOf("srv-two")).queryByRole("alert")).toBeNull());
  await waitFor(() => expect(nameButton("srv-two")).toHaveFocus());

  fireEvent.click(within(await openMenu("srv-two")).getByRole("menuitem", { name: "Remove…" }));
  const again = await screen.findByRole("alertdialog", { name: "Remove srv-two?" });
  fireEvent.click(within(again).getByRole("button", { name: "Remove" }));
  const second = await within(rowOf("srv-two")).findByRole("alert");
  fireEvent.keyDown(within(second).getByRole("button", { name: "Open details" }), {
    key: "Escape",
  });
  await waitFor(() => expect(within(rowOf("srv-two")).queryByRole("alert")).toBeNull());
});

test("a failed read after saving health arguments keeps the last redacted view", async () => {
  maskedCommand();
  const panel = renderPanel({ folder: freshFolder() });
  await checkNow("srv-m");
  await openDetails("srv-m");
  await waitFor(() => expect(document.body.textContent).toContain("--quick --token=••• (hidden)"));
  fireEvent.click(await screen.findByRole("button", { name: "Arguments…" }));
  const box = screen.getByRole("textbox", { name: "Arguments, one per line" });
  fireEvent.change(box, { target: { value: "--plain\n--token=fake-pass-long" } });
  ext.extHealthSettings.mockRejectedValueOnce({ code: "failed", message: "unreadable" });
  fireEvent.click(screen.getByRole("button", { name: "Save arguments" }));
  await waitFor(() =>
    expect(panel.toast).toHaveBeenCalledWith(
      "The arguments were saved, but could not be read back; the last ones read are shown. unreadable",
      "error",
    ),
  );
  const text = document.body.textContent ?? "";
  expect(text).toContain("/opt/checks/check-m --quick --token=••• (hidden)");
  expect(text).not.toContain("--plain");
  expect(text).not.toContain("fake-pass-long");
  expect(text).not.toMatch(/check-m ••• \(hidden\) •••/);
});

test("check now pressed before the read settings render still runs the health commands", async () => {
  const folder = freshFolder();
  let finishRead: (s: unknown) => void = () => {};
  ext.extHealthSettings.mockReturnValueOnce(
    new Promise((resolve) => {
      finishRead = resolve;
    }),
  );
  jobResults.set("job-list", listResult([server("srv-h", "connected")]));
  renderPanel({ folder });
  await waitFor(() => expect(ext.extHealthSettings).toHaveBeenCalledTimes(1));
  const button = screen.getByRole("button", { name: "Check now" });
  await act(async () => {
    finishRead({
      intervalMinutes: 0,
      commands: { "srv-h": { program: "/opt/checks/h", args: [] } },
    });
    await Promise.resolve();
    await Promise.resolve();
    fireEvent.click(button);
  });
  await waitFor(() => expect(ext.extMcpList).toHaveBeenCalledWith(folder));
  await waitFor(() => expect(ext.extHealthRun).toHaveBeenCalledWith(folder));
  expect(ext.extHealthSettings).toHaveBeenCalledTimes(1);
});
