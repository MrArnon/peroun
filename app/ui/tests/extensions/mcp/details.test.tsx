import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { live, mocks, resetApi } from "../../workspace/helpers";
import {
  deferred,
  details,
  ext,
  freshFolder,
  jobResults,
  listResult,
  liveByKey,
  liveRow,
  type Outcome,
  resetExtApi,
  server,
} from "./mocks";
import {
  agentEvent,
  checkNow,
  innermost,
  nameButton,
  openDetails,
  renderPanel,
  rowOf,
  upTo,
} from "./render";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./mocks")).createExtApiMock());

beforeEach(() => {
  resetApi();
  resetExtApi();
});

afterEach(() => {
  cleanup();
});

const WARNING = "Details check this server: a local server is started, a remote one is contacted.";

test("details_warn_before_check", async () => {
  const folder = freshFolder();
  jobResults.set("job-list", listResult([server("srv-a", "connected")]));
  const pending = deferred<Outcome>();
  jobResults.set("job-get:srv-a", pending.promise);
  let warnedFirst: boolean | null = null;
  ext.extMcpGet.mockImplementation((name: string) => {
    warnedFirst = document.body.textContent?.includes(WARNING) ?? false;
    return Promise.resolve(`job-get:${name}`);
  });
  renderPanel({ folder });
  await checkNow("srv-a");
  expect(screen.queryByText(WARNING)).toBeNull();

  fireEvent.click(nameButton(rowOf("srv-a"), "srv-a"));
  await screen.findByRole("heading", { name: "srv-a" });
  await waitFor(() => expect(ext.extMcpGet).toHaveBeenCalledWith("srv-a", folder));
  expect(warnedFirst).toBe(true);
  expect(screen.getByText(WARNING)).toBeInTheDocument();

  pending.resolve({
    ok: true,
    result: details("srv-a", {
      transport: "http",
      command: null,
      args: [],
      url: "https://a.example.invalid/mcp",
    }),
  });
  await waitFor(() => expect(document.body.textContent).toContain("https://a.example.invalid/mcp"));
  expect(screen.getByText(WARNING)).toBeInTheDocument();
  expect(ext.extMcpGet).toHaveBeenCalledTimes(1);
});

const lineFor = (scope: HTMLElement, name: string) =>
  upTo(innermost(scope, name), (el) => el.textContent?.includes("••••") ?? false);

test("details_never_show_values", async () => {
  const folder = freshFolder();
  jobResults.set(
    "job-list",
    listResult([
      server("srv-kept", "connected", { inKeychain: true }),
      server("srv-web", "connected", {
        transport: "http",
        target: "https://w.example.invalid/mcp",
      }),
    ]),
  );
  jobResults.set("job-get:srv-kept", {
    ok: true,
    result: details("srv-kept", {
      command: "node",
      args: ["/srv/kept.mjs", "--api-key", "•••"],
      envNames: ["FAKE_TOKEN", "FAKE_LOG"],
      inKeychain: true,
    }),
  });
  jobResults.set("job-get:srv-web", {
    ok: true,
    result: details("srv-web", {
      transport: "http",
      command: null,
      args: [],
      url: "https://w.example.invalid/mcp?token=•••",
      headerNames: ["Authorization", "X-Demo"],
      inKeychain: false,
    }),
  });
  const { container } = renderPanel({ folder });
  await checkNow("srv-kept");

  await openDetails("srv-kept");
  await waitFor(() => expect(document.body.textContent).toContain("FAKE_TOKEN"));
  expect(screen.getByText("Environment")).toBeInTheDocument();
  for (const name of ["FAKE_TOKEN", "FAKE_LOG"]) {
    const line = lineFor(container, name);
    expect(line.textContent).toContain("•••• in the keychain");
    expect(line.textContent).not.toContain("in the agent's config file");
    expect(line.textContent?.includes(name === "FAKE_TOKEN" ? "FAKE_LOG" : "FAKE_TOKEN")).toBe(
      false,
    );
  }
  expectNoValueInputs(container);

  fireEvent.click(screen.getByRole("button", { name: "Back to MCP servers" }));
  await openDetails("srv-web");
  await waitFor(() => expect(document.body.textContent).toContain("Authorization"));
  expect(screen.getByText("Headers")).toBeInTheDocument();
  for (const name of ["Authorization", "X-Demo"]) {
    const line = lineFor(container, name);
    expect(line.textContent).toContain("•••• in the agent's config file");
    expect(line.textContent).not.toContain("in the keychain");
  }
  expectNoValueInputs(container);
});

const expectNoValueInputs = (container: HTMLElement) => {
  expect(container.querySelectorAll('input[type="password"]')).toHaveLength(0);
  expect(screen.queryAllByRole("textbox", { name: /value/i })).toHaveLength(0);
  const text = document.body.textContent ?? "";
  for (const fragment of ["[REDACTED]", "fake-", "Bearer"]) {
    expect(text).not.toContain(fragment);
  }
};

test("per_session_reconnect", async () => {
  const folder = freshFolder();
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "running"),
    live("k3", "/work/gamma", "ready"),
  ]);
  liveByKey.set("k1", [liveRow("srv-a", "connected")]);
  liveByKey.set("k2", [liveRow("srv-a", "failed", "could not reach it")]);
  liveByKey.set("k3", [liveRow("srv-other", "connected")]);
  jobResults.set("job-list", listResult([server("srv-a", "connected")]));
  renderPanel({ folder });
  await checkNow("srv-a");
  await waitFor(() => expect(rowOf("srv-a").textContent).toMatch(/in 2 open sessions/));
  const heading = await openDetails("srv-a");
  const frame = upTo(
    heading,
    (el) => within(el).queryAllByRole("button", { name: "Back to MCP servers" }).length > 0,
  );

  await waitFor(() =>
    expect(within(frame).getAllByRole("button", { name: /Reconnect/ })).toHaveLength(2),
  );
  const sessionLine = (folderName: string) =>
    upTo(
      innermost(frame, folderName),
      (el) => within(el).queryAllByRole("button", { name: /Reconnect/ }).length > 0,
    );
  expect(frame.textContent).not.toContain("gamma");
  const alpha = sessionLine("alpha");
  const beta = sessionLine("beta");
  expect(alpha.textContent).toContain("Connected");
  expect(alpha.textContent).not.toContain("beta");
  expect(beta.textContent).toContain("Failed");
  expect(beta.textContent).not.toContain("alpha");

  liveByKey.set("k2", [liveRow("srv-a", "connected")]);
  const asked = ext.agentMcpStatus.mock.calls.length;
  fireEvent.click(within(beta).getByRole("button", { name: /Reconnect/ }));
  await waitFor(() => expect(ext.agentMcpReconnect).toHaveBeenCalledWith("k2", "srv-a"));
  expect(ext.agentMcpReconnect).toHaveBeenCalledTimes(1);
  await waitFor(() =>
    expect(ext.agentMcpStatus.mock.calls.slice(asked).map((c) => c[0])).toContain("k2"),
  );
  const again = ext.agentMcpStatus.mock.calls.findIndex((c, i) => i >= asked && c[0] === "k2");
  expect(ext.agentMcpStatus.mock.invocationCallOrder[again]).toBeGreaterThan(
    ext.agentMcpReconnect.mock.invocationCallOrder[0],
  );
  await waitFor(() => expect(sessionLine("beta").textContent).toContain("Connected"));
  expect(ext.extMcpList).toHaveBeenCalledTimes(1);
  expect(ext.extHealthRun).not.toHaveBeenCalled();
});

const TURN_OFF = "Turn off in this folder";
const TURN_ON = "Turn on in this folder";

test("turn_off_in_this_folder", async () => {
  // An open session in the chosen folder carries the change.
  const folder = freshFolder();
  mocks.agentList.mockResolvedValue([live("k1", folder, "ready")]);
  liveByKey.set("k1", [liveRow("srv-a", "connected")]);
  ext.extSessionsInFolder.mockImplementation((f: string) =>
    Promise.resolve(f === folder ? ["k1"] : []),
  );
  jobResults.set(
    "job-list",
    listResult([server("srv-a", "connected"), server("srv-b", "disabled")]),
  );
  const panel = renderPanel({ folder });
  await checkNow("srv-a");
  const sessionsCalls = ext.extSessionsInFolder.mock.calls.length;
  await openDetails("srv-a");
  await waitFor(() =>
    expect(ext.extSessionsInFolder.mock.calls.length).toBeGreaterThan(sessionsCalls),
  );
  expect(ext.extSessionsInFolder).toHaveBeenLastCalledWith(folder);
  const off = await screen.findByRole("button", { name: TURN_OFF });
  await waitFor(() => expect(off).toBeEnabled());
  const asked = ext.agentMcpStatus.mock.calls.length;
  fireEvent.click(off);
  await waitFor(() => expect(ext.agentMcpToggle).toHaveBeenCalledWith("k1", "srv-a", false));
  await waitFor(() =>
    expect(ext.agentMcpStatus.mock.calls.slice(asked).map((c) => c[0])).toContain("k1"),
  );
  const again = ext.agentMcpStatus.mock.calls.findIndex((c, i) => i >= asked && c[0] === "k1");
  expect(ext.agentMcpStatus.mock.invocationCallOrder[again]).toBeGreaterThan(
    ext.agentMcpToggle.mock.invocationCallOrder[0],
  );
  expect(ext.extMcpList).toHaveBeenCalledTimes(1);
  expect(ext.extHealthRun).not.toHaveBeenCalled();
  expect(mocks.agentStart).not.toHaveBeenCalled();

  // An agent event in any session asks again which sessions sit in the folder.
  let count = ext.extSessionsInFolder.mock.calls.length;
  agentEvent("k1", { kind: "closed", reason: "agent process exited" });
  await waitFor(() => expect(ext.extSessionsInFolder.mock.calls.length).toBeGreaterThan(count));
  expect(ext.extSessionsInFolder).toHaveBeenLastCalledWith(folder);

  // A server the check reports Off is turned back on.
  fireEvent.click(screen.getByRole("button", { name: "Back to MCP servers" }));
  await openDetails("srv-b");
  const on = await screen.findByRole("button", { name: TURN_ON });
  expect(screen.queryByRole("button", { name: TURN_OFF })).toBeNull();
  await waitFor(() => expect(on).toBeEnabled());
  fireEvent.click(on);
  await waitFor(() => expect(ext.agentMcpToggle).toHaveBeenCalledWith("k1", "srv-b", true));
  expect(ext.agentMcpToggle).toHaveBeenCalledTimes(2);

  // A folder change asks again too.
  count = ext.extSessionsInFolder.mock.calls.length;
  const moved = freshFolder();
  panel.update({ folder: moved });
  await waitFor(() => expect(ext.extSessionsInFolder).toHaveBeenCalledWith(moved));
  expect(ext.extSessionsInFolder.mock.calls.length).toBeGreaterThan(count);
  panel.unmount();
  ext.agentMcpToggle.mockClear();

  // No open session in the folder: the button explains and sends nothing.
  const empty = freshFolder();
  ext.extSessionsInFolder.mockResolvedValue([]);
  mocks.agentList.mockResolvedValue([live("k5", "/work/elsewhere", "ready")]);
  liveByKey.set("k5", [liveRow("srv-a", "connected")]);
  jobResults.set("job-list", listResult([server("srv-a", "connected")]));
  renderPanel({ folder: empty });
  await checkNow("srv-a");
  await openDetails("srv-a");
  await waitFor(() => expect(ext.extSessionsInFolder).toHaveBeenCalledWith(empty));
  const lonely = await screen.findByRole("button", { name: TURN_OFF });
  await waitFor(() =>
    expect(lonely).toHaveAccessibleDescription(/Open a session in this folder to turn it off/),
  );
  expect(lonely).toBeDisabled();
  fireEvent.click(lonely);
  cleanup();

  // Everywhere: no folder to carry the change.
  ext.extSessionsInFolder.mockClear();
  jobResults.set("job-list", listResult([server("srv-everywhere", "connected")]));
  renderPanel({ folder: null });
  await checkNow("srv-everywhere");
  expect(ext.extMcpList).toHaveBeenLastCalledWith(null);
  await openDetails("srv-everywhere");
  const nowhere = await screen.findByRole("button", { name: TURN_OFF });
  expect(nowhere).toBeDisabled();
  expect(nowhere).toHaveAccessibleDescription(/Choose a folder first/);
  fireEvent.click(nowhere);
  expect(ext.extSessionsInFolder).not.toHaveBeenCalled();
  expect(ext.agentMcpToggle).not.toHaveBeenCalled();
  expect(mocks.agentStart).not.toHaveBeenCalled();
});

test("health_command_pick_and_remove", async () => {
  const folder = freshFolder();
  jobResults.set("job-list", listResult([server("srv-a", "connected")]));
  ext.extHealthPick.mockResolvedValue({ program: "/opt/checks/check-a", args: ["--quick"] });
  renderPanel({ folder });
  await checkNow("srv-a");
  await openDetails("srv-a");

  const add = await screen.findByRole("button", { name: "Add a health command…" });
  fireEvent.click(add);
  await waitFor(() => expect(ext.extHealthPick).toHaveBeenCalledWith("srv-a"));
  await waitFor(() => expect(document.body.textContent).toContain("/opt/checks/check-a"));
  expect(document.body.textContent).toContain("--quick");
  expect(screen.getByRole("button", { name: "Change program…" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Arguments…" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Add a health command…" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Arguments…" }));
  expect(
    (await screen.findAllByText(/Do not put secrets in the arguments\./)).length,
  ).toBeGreaterThan(0);

  fireEvent.click(screen.getByRole("button", { name: /^Remove( health command)?$/ }));
  await waitFor(() => expect(ext.extHealthRemove).toHaveBeenCalledWith("srv-a"));
  expect(ext.extMcpRemove).not.toHaveBeenCalled();
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "Add a health command…" })).toBeInTheDocument(),
  );
});
