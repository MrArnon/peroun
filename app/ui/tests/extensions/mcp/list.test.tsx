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
  type ServerRow,
  server,
  toastMessages,
} from "./mocks";
import {
  BRANDS,
  checkNow,
  closeMenu,
  expectShape,
  extChanged,
  hasWord,
  openMenu,
  renderPanel,
  rowOf,
  type ShapeKind,
  serverList,
  waitForRow,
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

const NOT_CHECKED_YET = "Not checked yet. Check now lists this folder's servers.";
const NOTICE = /Checking starts every configured local server/;

test("rows_show_status_text_and_scope", async () => {
  const folder = freshFolder();
  const rows: { s: ServerRow; text: string; kind: ShapeKind; scope: string | null }[] = [
    {
      s: server("srv-ok", "connected", { target: "node /srv/ok.mjs", scope: "user" }),
      text: "Connected",
      kind: "ok",
      scope: "You",
    },
    {
      s: server("srv-fail", "failed", {
        target: "npx failing-server",
        detail: "could not start",
        scope: "project",
      }),
      text: "Failed",
      kind: "problem",
      scope: "Project",
    },
    {
      s: server("srv-auth", "needsAuth", {
        transport: "http",
        target: "https://auth.example.invalid/mcp",
        scope: "local",
      }),
      text: "Needs sign-in",
      kind: "attention",
      scope: "Local",
    },
    {
      s: server("srv-approve", "needsApproval", { target: "node /srv/shared.mjs" }),
      text: "Needs approval",
      kind: "attention",
      scope: null,
    },
    {
      s: server("srv-pending", "pending", {
        transport: "sse",
        target: "https://events.example.invalid/stream",
        scope: "user",
      }),
      text: "Starting",
      kind: "busy",
      scope: "You",
    },
    {
      s: server("srv-disabled", "disabled", { target: "node /srv/quiet.mjs" }),
      text: "Off",
      kind: "off",
      scope: null,
    },
    {
      s: server("srv-notchecked", "notChecked", { target: "node /srv/later.mjs", scope: "local" }),
      text: "Not checked",
      kind: "unknown",
      scope: "Local",
    },
    {
      s: server("srv-unknown", "unknown", {
        transport: "http",
        target: "https://odd.example.invalid/mcp",
      }),
      text: "Unknown",
      kind: "unknown",
      scope: null,
    },
    {
      s: server("plugin:demo-tools:demo-echo", "connected", {
        target: "node /srv/echo.mjs",
        scope: "plugin",
        readOnly: true,
      }),
      text: "Connected",
      kind: "ok",
      scope: "Plugin",
    },
    {
      s: server("srv-managed", "connected", {
        target: "node /srv/org.mjs",
        scope: "managed",
        readOnly: true,
      }),
      text: "Connected",
      kind: "ok",
      scope: "Managed",
    },
  ];
  jobResults.set("job-list", listResult(rows.map((r) => r.s)));
  renderPanel({ folder });
  await checkNow("srv-ok");

  const transportWord = { stdio: "program", http: "http", sse: "sse", other: "other" } as const;
  for (const { s, text, kind, scope } of rows) {
    const row = rowOf(s.name);
    expect(within(row).getAllByText(text).length).toBeGreaterThan(0);
    expectShape(row, kind, text);
    expect(row.textContent).toContain(s.target);
    expect(hasWord(row, transportWord[s.transport])).toBe(true);
    const badges = ["You", "Project", "Local", "Plugin", "Managed"];
    for (const badge of badges) {
      if (badge === scope) expect(within(row).getByText(badge)).toBeInTheDocument();
      else expect(within(row).queryByText(badge)).toBeNull();
    }
  }
  expect(rowOf("srv-fail").textContent).toContain("Failed: could not start");
  expect(rowOf("srv-approve").textContent).not.toContain("Starting");
  expect(within(rowOf("srv-auth")).getByRole("button", { name: "Sign in" })).toBeInTheDocument();
  expect(within(rowOf("srv-ok")).queryByRole("button", { name: "Sign in" })).toBeNull();
  expect(within(serverList()).queryAllByRole("switch")).toHaveLength(0);
  expect(document.body.textContent).not.toMatch(BRANDS);
});

test("live_status_merges_with_check", async () => {
  const folder = freshFolder();
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  liveByKey.set("k1", [liveRow("srv-a", "failed")]);
  jobResults.set("job-list", listResult([server("srv-a", "connected")]));
  const first = renderPanel({ folder });
  await checkNow("srv-a");
  await waitFor(() => expect(rowOf("srv-a").textContent).toMatch(/in 1 open session\b/));
  const row = rowOf("srv-a");
  expect(within(row).getAllByText("Failed").length).toBeGreaterThan(0);
  expectShape(row, "problem", "Failed");
  expect(row.textContent).not.toContain("Connected");
  first.unmount();

  // The worst live status across sessions wins: needs-auth over pending and connected.
  const many = freshFolder();
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "running"),
    live("k3", "/work/gamma", "waiting"),
  ]);
  liveByKey.set("k1", [liveRow("srv-a", "connected")]);
  liveByKey.set("k2", [liveRow("srv-a", "needs-auth")]);
  liveByKey.set("k3", [liveRow("srv-a", "pending")]);
  const second = renderPanel({ folder: many });
  await checkNow("srv-a");
  await waitFor(() => expect(rowOf("srv-a").textContent).toMatch(/in 3 open sessions/));
  expect(within(rowOf("srv-a")).getAllByText("Needs sign-in").length).toBeGreaterThan(0);
  second.unmount();

  // Without live rows the check speaks, with its time.
  const quiet = freshFolder();
  mocks.agentList.mockResolvedValue([live("k9", "/work/omega", "ready")]);
  liveByKey.clear();
  jobResults.set(
    "job-list",
    listResult([server("srv-a", "connected")], Date.now() - 3 * 60_000 - 1_000),
  );
  renderPanel({ folder: quiet });
  await checkNow("srv-a");
  await waitFor(() => expect(ext.agentMcpStatus).toHaveBeenCalledWith("k9"));
  const calm = rowOf("srv-a");
  expect(within(calm).getAllByText("Connected").length).toBeGreaterThan(0);
  expect(calm.textContent).toMatch(/3 min ago/);
  expect(calm.textContent).not.toMatch(/open session/);
  expectShape(calm, "ok", "Connected");
});

test("plugin_and_managed_servers_read_only", async () => {
  const folder = freshFolder();
  jobResults.set(
    "job-list",
    listResult([
      server("srv-mine", "connected", { scope: "user" }),
      server("plugin:demo-tools:demo-echo", "connected", { scope: "plugin", readOnly: true }),
      server("srv-org", "connected", { scope: "managed", readOnly: true }),
    ]),
  );
  jobResults.set("job-get:plugin:demo-tools:demo-echo", {
    ok: true,
    result: details("plugin:demo-tools:demo-echo", {
      scope: "plugin",
      command: "stdio",
      args: [],
      envNames: ["PLUGIN_ROOT"],
      readOnly: true,
    }),
  });
  jobResults.set("job-get:srv-org", {
    ok: true,
    result: details("srv-org", { scope: "managed", readOnly: true }),
  });
  renderPanel({ folder });
  await checkNow("srv-mine");

  const menuLabels = async (name: string) => {
    const menu = await openMenu(name);
    const labels = within(menu)
      .getAllByRole("menuitem")
      .map((item) => item.textContent?.trim());
    await closeMenu(name);
    return labels;
  };

  expect(await menuLabels("plugin:demo-tools:demo-echo")).toEqual(["Details"]);
  expect(await menuLabels("srv-org")).toEqual(["Details"]);
  expect(await menuLabels("srv-mine")).toContain("Remove…");

  expect(rowOf("plugin:demo-tools:demo-echo").textContent).toContain("from plugin demo-tools");
  expect(rowOf("srv-org").textContent).toContain("set by your organisation");
  for (const name of ["plugin:demo-tools:demo-echo", "srv-org"]) {
    expect(within(rowOf(name)).queryByRole("button", { name: /remove/i })).toBeNull();
  }

  for (const name of ["plugin:demo-tools:demo-echo", "srv-org"]) {
    fireEvent.click(
      within(rowOf(name))
        .getAllByRole("button")
        .find((b) => b.textContent?.includes(name)) as HTMLElement,
    );
    await screen.findByRole("heading", { name });
    await waitFor(() => expect(ext.extMcpGet).toHaveBeenCalledWith(name, folder));
    expect(screen.queryByRole("button", { name: /remove/i })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Back to MCP servers" }));
    await waitForRow(name);
  }
  expect(ext.extMcpRemove).not.toHaveBeenCalled();
});

test("check_now_runs_check", async () => {
  const folder = freshFolder();
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "running"),
    live("k3", "/work/gamma", "closed"),
  ]);
  const rows1 = [liveRow("srv-a", "connected")];
  const rows2 = [liveRow("srv-a", "failed"), liveRow("srv-b", "pending")];
  liveByKey.set("k1", rows1);
  liveByKey.set("k2", rows2);
  ext.extHealthSettings.mockResolvedValue({
    intervalMinutes: 15,
    commands: { "srv-a": { program: "/opt/checks/check-a", args: [] } },
  });
  const pending = deferred<Outcome>();
  jobResults.set("job-list", pending.promise);
  const panel = renderPanel({ folder });
  const select = screen.getByRole("combobox", { name: "Automatic checks" });
  await waitFor(() => expect(select).toHaveDisplayValue("Every 15 minutes"));
  await waitFor(() => expect(ext.agentMcpStatus).toHaveBeenCalledWith("k1"));
  const before = ext.agentMcpStatus.mock.calls.length;
  const liveBefore = panel.onLiveStatus.mock.calls.length;

  fireEvent.click(screen.getByRole("button", { name: "Check now" }));
  await waitFor(() => expect(ext.extMcpList).toHaveBeenCalledWith(folder));
  expect(screen.getAllByText(/Checking…/).length).toBeGreaterThan(0);
  pending.resolve(listResult([server("srv-a", "connected"), server("srv-b", "connected")]));
  await waitForRow("srv-a");
  await waitFor(() => expect(ext.extHealthRun).toHaveBeenCalledWith(folder));
  expect(ext.extHealthRun.mock.invocationCallOrder[0]).toBeGreaterThan(
    ext.extMcpList.mock.invocationCallOrder[0],
  );
  expect(ext.extMcpList).toHaveBeenCalledTimes(1);
  expect(ext.extHealthRun).toHaveBeenCalledTimes(1);

  await waitFor(() => {
    const asked = ext.agentMcpStatus.mock.calls.slice(before).map((c) => c[0]);
    expect(asked).toContain("k1");
    expect(asked).toContain("k2");
  });
  expect(ext.agentMcpStatus.mock.calls.map((c) => c[0])).not.toContain("k3");
  await waitFor(() => {
    const reports = panel.onLiveStatus.mock.calls.slice(liveBefore);
    expect(reports).toContainEqual(["k1", rows1]);
    expect(reports).toContainEqual(["k2", rows2]);
  });
  expect(panel.onLiveStatus.mock.calls.map((c) => c[0])).not.toContain("k3");
  await waitFor(() => expect(screen.getAllByText(/Checked just now/).length).toBeGreaterThan(0));
  panel.unmount();

  // Without health commands the check is the list alone.
  const plain = freshFolder();
  ext.extHealthSettings.mockResolvedValue({ intervalMinutes: 5, commands: {} });
  ext.extHealthRun.mockClear();
  jobResults.set("job-list", listResult([server("srv-c", "connected")]));
  renderPanel({ folder: plain });
  await waitFor(() =>
    expect(screen.getByRole("combobox", { name: "Automatic checks" })).toHaveDisplayValue(
      "Every 5 minutes",
    ),
  );
  await checkNow("srv-c");
  expect(ext.extMcpList).toHaveBeenLastCalledWith(plain);
  expect(ext.extHealthRun).not.toHaveBeenCalled();
});

test("interval_setting_persists_and_watches", async () => {
  const folder = freshFolder();
  ext.extHealthSettings.mockResolvedValue({ intervalMinutes: 15, commands: {} });
  const panel = renderPanel({ folder, visible: false });
  await Promise.resolve();
  expect(ext.extHealthWatch).not.toHaveBeenCalledWith(true, expect.anything());

  panel.update({ visible: true });
  await waitFor(() => expect(ext.extHealthWatch).toHaveBeenLastCalledWith(true, folder));
  const select = screen.getByRole("combobox", { name: "Automatic checks" });
  await waitFor(() => expect(select).toHaveDisplayValue("Every 15 minutes"));
  expect(
    within(select)
      .getAllByRole("option")
      .map((o) => o.textContent),
  ).toEqual(["Off", "Every 5 minutes", "Every 15 minutes", "Every hour"]);
  expect(select).toHaveAccessibleDescription(
    "Turning this on lets Peroun check on its own, at this interval, while this tab is open.",
  );

  const hour = within(select).getByRole("option", { name: "Every hour" }) as HTMLOptionElement;
  fireEvent.change(select, { target: { value: hour.value } });
  await waitFor(() => expect(ext.extHealthSetInterval).toHaveBeenCalledWith(60));
  expect(select).toHaveDisplayValue("Every hour");

  const other = freshFolder();
  panel.update({ folder: other });
  await waitFor(() => expect(ext.extHealthWatch).toHaveBeenLastCalledWith(true, other));
  panel.update({ visible: false });
  await waitFor(() => expect(ext.extHealthWatch).toHaveBeenLastCalledWith(false, null));
  panel.update({ visible: true });
  await waitFor(() => expect(ext.extHealthWatch).toHaveBeenLastCalledWith(true, other));
  const calls = ext.extHealthWatch.mock.calls.length;
  panel.unmount();
  await waitFor(() => expect(ext.extHealthWatch.mock.calls.length).toBeGreaterThan(calls));
  expect(ext.extHealthWatch).toHaveBeenLastCalledWith(false, null);
  expect(ext.extMcpList).not.toHaveBeenCalled();
  expect(ext.extHealthRun).not.toHaveBeenCalled();

  // Off is what a fresh settings file gives.
  ext.extHealthSettings.mockResolvedValue({ intervalMinutes: 0, commands: {} });
  renderPanel({ folder: freshFolder() });
  await waitFor(() =>
    expect(screen.getByRole("combobox", { name: "Automatic checks" })).toHaveDisplayValue("Off"),
  );
  expect(ext.extHealthSetInterval).toHaveBeenCalledTimes(1);
});

test("needs_approval_row_explained", async () => {
  const folder = freshFolder();
  jobResults.set(
    "job-list",
    listResult([server("srv-shared", "needsApproval", { scope: "project" })]),
  );
  renderPanel({ folder });
  const row = await checkNow("srv-shared");
  expect(within(row).getAllByText("Needs approval").length).toBeGreaterThan(0);
  expectShape(row, "attention", "Needs approval");
  expect(row.textContent).toContain("Approve it in a terminal session in this folder.");
  expect(row.textContent).not.toContain("Starting");
});

test("no_check_until_asked", async () => {
  const first = freshFolder();
  mocks.agentList.mockResolvedValue([live("k1", first, "ready")]);
  ext.extHealthSettings.mockResolvedValue({
    intervalMinutes: 0,
    commands: { "srv-a": { program: "/opt/checks/check-a", args: [] } },
  });
  jobResults.set("job-list", listResult([server("srv-a", "connected")]));
  const panel = renderPanel({ folder: first, visible: false });
  await Promise.resolve();

  let asked = ext.agentMcpStatus.mock.calls.length;
  panel.update({ visible: true });
  await waitFor(() => expect(ext.agentMcpStatus.mock.calls.length).toBeGreaterThan(asked));
  expect(ext.agentMcpStatus).toHaveBeenLastCalledWith("k1");

  asked = ext.agentMcpStatus.mock.calls.length;
  const second = freshFolder();
  panel.update({ folder: second });
  await waitFor(() => expect(ext.agentMcpStatus.mock.calls.length).toBeGreaterThan(asked));

  asked = ext.agentMcpStatus.mock.calls.length;
  extChanged("mcp");
  await waitFor(() => expect(ext.agentMcpStatus.mock.calls.length).toBeGreaterThan(asked));

  expect(ext.extMcpList).not.toHaveBeenCalled();
  expect(ext.extHealthRun).not.toHaveBeenCalled();
  expect(screen.getByText(NOTICE)).toBeInTheDocument();
  expect(screen.getByText(NOT_CHECKED_YET)).toBeInTheDocument();
  expect(screen.queryByText("srv-a")).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Check now" }));
  await waitFor(() => expect(ext.extMcpList).toHaveBeenCalledWith(second));
  await waitForRow("srv-a");
  expect(screen.queryByText(NOT_CHECKED_YET)).toBeNull();
  expect(screen.getByText(NOTICE)).toBeInTheDocument();
  expect(ext.extMcpList).toHaveBeenCalledTimes(1);

  // A folder that was never checked says so again; the checked one keeps its rows.
  panel.update({ folder: first });
  await waitFor(() => expect(screen.getByText(NOT_CHECKED_YET)).toBeInTheDocument());
  panel.update({ folder: second });
  await waitForRow("srv-a");
  expect(ext.extMcpList).toHaveBeenCalledTimes(1);
});

test("sign_in_opens_terminal", async () => {
  const folder = freshFolder();
  jobResults.set(
    "job-list",
    listResult([
      server("srv-auth", "needsAuth", {
        transport: "http",
        target: "https://auth.example.invalid/mcp",
      }),
    ]),
  );
  ext.extMcpLogin.mockResolvedValue({ ptyId: "pty-7", hint: "Follow the address it prints." });
  const panel = renderPanel({ folder });
  const row = await checkNow("srv-auth");
  fireEvent.click(within(row).getByRole("button", { name: "Sign in" }));
  await waitFor(() => expect(ext.extMcpLogin).toHaveBeenCalledWith("srv-auth", folder, 100, 30));
  await waitFor(() =>
    expect(panel.onOpenTerminal).toHaveBeenCalledWith("pty-7", "Sign in: srv-auth"),
  );
  await waitFor(() =>
    expect(toastMessages(panel.toast)).toContain("Follow the address it prints."),
  );
});

test("untrusted_folder_explained", async () => {
  const folder = freshFolder();
  jobResults.set("job-list", listResult([server("srv-later", "notChecked", { scope: "local" })]));
  renderPanel({ folder });
  const row = await checkNow("srv-later");
  expect(within(row).getAllByText("Not checked").length).toBeGreaterThan(0);
  expect(row.textContent).toContain(
    "Not checked: this folder is not trusted yet. Open a session in it and trust the folder.",
  );
  expectShape(row, "unknown", "Not checked");
});

test("text_rendered_inert", async () => {
  const folder = freshFolder();
  const alert = vi.spyOn(window, "alert").mockImplementation(() => {});
  const markup = "<img src=x onerror=alert(1)>";
  jobResults.set(
    "job-list",
    listResult([
      server("srv-xss", "failed", {
        target: "node <script>alert(2)</script>",
        detail: markup,
      }),
    ]),
  );
  jobResults.set("job-get:srv-xss", {
    ok: true,
    result: {
      name: "srv-xss",
      scope: "user",
      transport: "stdio",
      command: "node",
      args: ["<b>bold</b>", "[link](https://example.invalid)"],
      url: null,
      envNames: ["<i>NAME</i>"],
      headerNames: [],
      inKeychain: false,
      status: "failed",
      readOnly: false,
    },
  });
  const { container } = renderPanel({ folder });
  const row = await checkNow("srv-xss");
  expect(row.textContent).toContain(markup);
  expect(row.textContent).toContain("<script>alert(2)</script>");
  expect(container.querySelector("img, script, b, i, a")).toBeNull();

  fireEvent.click(
    within(row)
      .getAllByRole("button")
      .find((b) => b.textContent?.includes("srv-xss")) as HTMLElement,
  );
  await waitFor(() => expect(document.body.textContent).toContain("<b>bold</b>"));
  expect(document.body.textContent).toContain("<i>NAME</i>");
  expect(document.body.textContent).toContain("[link](https://example.invalid)");
  expect(container.querySelector("img, script, b, i, a")).toBeNull();
  expect(screen.queryAllByRole("link")).toHaveLength(0);
  expect(alert).not.toHaveBeenCalled();
  alert.mockRestore();
});
