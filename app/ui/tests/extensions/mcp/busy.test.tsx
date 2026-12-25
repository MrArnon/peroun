import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { live, mocks, resetApi } from "../../workspace/helpers";
import {
  deferred,
  ext,
  freshFolder,
  jobResults,
  listResult,
  liveByKey,
  liveRow,
  resetExtApi,
  server,
} from "./mocks";
import { checkNow, openDetails, renderPanel } from "./render";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./mocks")).createExtApiMock());

beforeEach(() => {
  resetApi();
  resetExtApi();
});

afterEach(cleanup);

// Busy controls stay focusable, say so, and ignore a second press.
const expectBusy = (button: HTMLElement) => {
  expect(button).not.toBeDisabled();
  expect(button).toHaveAttribute("aria-disabled", "true");
  expect(button).toHaveAttribute("aria-busy", "true");
};

const expectIdle = (button: HTMLElement) => {
  expect(button).not.toHaveAttribute("aria-disabled");
  expect(button).not.toHaveAttribute("aria-busy");
};

test("Add server is busy while the add runs", async () => {
  const answer = deferred<string>();
  ext.extMcpAdd.mockReturnValue(answer.promise);
  renderPanel({ folder: freshFolder() });
  fireEvent.click(screen.getByRole("button", { name: "Add server" }));
  await screen.findByRole("heading", { name: "Add an MCP server" });
  fireEvent.change(screen.getAllByRole("textbox", { name: /name/i })[0], {
    target: { value: "demo-busy" },
  });
  fireEvent.change(screen.getByRole("textbox", { name: "Program" }), { target: { value: "npx" } });
  const buttons = screen.getAllByRole("button", { name: "Add server" });
  const submit = buttons[buttons.length - 1];
  submit.focus();
  fireEvent.click(submit);
  await waitFor(() => expectBusy(submit));
  expect(submit).toHaveFocus();
  fireEvent.click(submit);
  expect(ext.extMcpAdd).toHaveBeenCalledTimes(1);
  answer.resolve("job-add");
});

test("Save arguments, Reconnect and the folder switch are busy while they run", async () => {
  const folder = freshFolder();
  mocks.agentList.mockResolvedValue([live("k1", folder, "ready")]);
  liveByKey.set("k1", [liveRow("srv-a", "failed", "could not reach it")]);
  ext.extSessionsInFolder.mockResolvedValue(["k1"]);
  ext.extHealthSettings.mockResolvedValue({
    intervalMinutes: 0,
    commands: { "srv-a": { program: "/opt/checks/check-a", args: [] } },
  });
  jobResults.set("job-list", listResult([server("srv-a", "connected")]));
  renderPanel({ folder });
  await checkNow("srv-a");
  await openDetails("srv-a");

  const saved = deferred<undefined>();
  ext.extHealthSetArgs.mockReturnValue(saved.promise);
  fireEvent.click(await screen.findByRole("button", { name: "Arguments…" }));
  const save = screen.getByRole("button", { name: "Save arguments" });
  fireEvent.click(save);
  await waitFor(() => expectBusy(save));
  fireEvent.click(save);
  expect(ext.extHealthSetArgs).toHaveBeenCalledTimes(1);
  saved.resolve(undefined);

  const reconnected = deferred<undefined>();
  ext.agentMcpReconnect.mockReturnValue(reconnected.promise);
  const reconnect = await screen.findByRole("button", { name: /Reconnect/ });
  fireEvent.click(reconnect);
  await waitFor(() => expectBusy(reconnect));
  fireEvent.click(reconnect);
  expect(ext.agentMcpReconnect).toHaveBeenCalledTimes(1);
  reconnected.resolve(undefined);
  await waitFor(() => expectIdle(reconnect));

  const toggled = deferred<undefined>();
  ext.agentMcpToggle.mockReturnValue(toggled.promise);
  const off = await screen.findByRole("button", { name: "Turn off in this folder" });
  await waitFor(() => expect(off).toBeEnabled());
  fireEvent.click(off);
  await waitFor(() => expectBusy(off));
  fireEvent.click(off);
  expect(ext.agentMcpToggle).toHaveBeenCalledTimes(1);
  toggled.resolve(undefined);
  await waitFor(() => expectIdle(off));
});
