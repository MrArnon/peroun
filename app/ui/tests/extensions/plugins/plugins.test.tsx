import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { MarketplacesPanel } from "../../../src/extensions/marketplaces/MarketplacesPanel";
import { PluginsPanel } from "../../../src/extensions/plugins/PluginsPanel";
import { live, mocks, resetApi } from "../../workspace/helpers";
import {
  available,
  callsOf,
  deferred,
  emitChanged,
  expectNoBrand,
  ext,
  type FakeJobs,
  fail,
  fakeJobs,
  handlers,
  isDisabled,
  list,
  ok,
  plugin,
  reloaded,
  resetExtApi,
  rowOf,
  toasted,
} from "./helpers";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());

let jobs: FakeJobs;

beforeEach(() => {
  resetApi();
  resetExtApi();
  jobs = fakeJobs();
});

afterEach(cleanup);

const props = (over: Partial<PanelProps> = {}): PanelProps => ({
  folder: "/work/alpha",
  jobs: jobs as unknown as PanelProps["jobs"],
  visible: true,
  onOpenTerminal: vi.fn(),
  ...over,
});

const NEEDS_TERMINAL =
  "This plugin runs an install command. Install it in a terminal to review that command first.";

const installedList = async () => screen.findByRole("list", { name: "Installed plugins" });

const showAvailable = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "Show available plugins" }));
  return screen.findByRole("list", { name: "Available plugins" });
};

const chooseScope = async (name: string, label: string) => {
  if (!screen.queryByRole("menuitem", { name: label })) {
    fireEvent.click(await screen.findByRole("button", { name: `Install ${name}` }));
  }
  fireEvent.click(await screen.findByRole("menuitem", { name: label }));
};

const openMenuItem = async (name: string, item: string) => {
  fireEvent.click(await screen.findByRole("button", { name: `More actions for ${name}` }));
  fireEvent.click(await screen.findByRole("menuitem", { name: item }));
};

const lastAction = () => {
  const calls = callsOf("extPluginAction");
  return calls[calls.length - 1][0];
};

const pressEscape = (dialog: HTMLElement) => {
  const active = document.activeElement;
  const target = active instanceof HTMLElement && dialog.contains(active) ? active : dialog;
  fireEvent.keyDown(target, { key: "Escape" });
};

// The smallest element around a component's name that says more than the name, or its row.
const componentRow = (name: string) => {
  const exact = new RegExp(`(^|\\s)${name}(\\s|$)`);
  let node: HTMLElement = screen.getByText(exact);
  while (
    node.parentElement &&
    (node.textContent ?? "").trim() === name &&
    !node.matches("li, tr, [role='row']")
  ) {
    node = node.parentElement;
  }
  return node.textContent ?? "";
};

const tick = () => act(async () => {});

// Emphasis elements whose text is a fragment of the data: proof that markup was interpreted.
const markupFrom = (root: HTMLElement, fragments: string[]) =>
  Array.from(root.querySelectorAll("b, strong, em, i")).filter((el) =>
    fragments.includes((el.textContent ?? "").trim()),
  );

test("installed_rows_show_state_scope_and_version", async () => {
  handlers.extPlugins = () =>
    ok(
      list([
        plugin("alpha", { version: "1.2.0", scope: "user", enabled: true }),
        plugin("beta", {
          version: "0.3.1",
          scope: "project",
          enabled: false,
          update: "0.4.0",
          projectPath: "/work/alpha",
        }),
        plugin("gamma", {
          version: "2.0.0",
          scope: "local",
          enabled: true,
          errors: ["Did not load: a dependency is missing", "Second problem"],
          projectPath: "/work/alpha",
        }),
      ]),
    );
  const { container } = render(<PluginsPanel {...props()} />);
  const installed = await installedList();
  await within(installed).findByRole("button", { name: "alpha" });

  const alpha = rowOf("alpha");
  expect(within(alpha).getAllByText("On").length).toBeGreaterThan(0);
  expect(within(alpha).queryByText("Off")).toBeNull();
  expect(within(alpha).queryByText("Problem")).toBeNull();
  expect(within(alpha).getByText("You")).toBeInTheDocument();
  expect(within(alpha).getByText(/^v?1\.2\.0$/)).toBeInTheDocument();
  expect(within(alpha).getByRole("switch", { name: "alpha" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  expect(within(alpha).getByRole("button", { name: "More actions for alpha" })).toBeInTheDocument();

  const beta = rowOf("beta");
  expect(within(beta).getAllByText("Off").length).toBeGreaterThan(0);
  expect(within(beta).queryByText("On")).toBeNull();
  expect(within(beta).getByText("Project")).toBeInTheDocument();
  expect(within(beta).getByText(/^v?0\.3\.1$/)).toBeInTheDocument();
  expect(within(beta).getByText(/Update to 0\.4\.0/)).toBeInTheDocument();
  expect(within(beta).getByRole("switch", { name: "beta" })).toHaveAttribute(
    "aria-checked",
    "false",
  );

  const gamma = rowOf("gamma");
  expect(within(gamma).getAllByText("Problem").length).toBeGreaterThan(0);
  expect(within(gamma).getByText("Local")).toBeInTheDocument();
  expect(within(gamma).getByText(/^v?2\.0\.0$/)).toBeInTheDocument();
  expect(within(gamma).getByText(/Did not load: a dependency is missing/)).toBeInTheDocument();
  expect(within(gamma).queryByText(/Second problem/)).toBeNull();

  expect(ext.extPlugins).toHaveBeenCalledWith("/work/alpha", false);
  expectNoBrand(container);
});

test("managed_rows_locked", async () => {
  handlers.extPlugins = () =>
    ok(list([plugin("org-tool", { scope: "managed", enabled: true, version: "4.1.0" })]));
  render(<PluginsPanel {...props()} />);
  await screen.findByRole("button", { name: "org-tool" });

  const row = rowOf("org-tool");
  const toggle = within(row).getByRole("switch", { name: "org-tool" });
  expect(isDisabled(toggle)).toBe(true);
  fireEvent.click(toggle);
  await tick();
  expect(ext.extPluginAction).not.toHaveBeenCalled();
  expect(toggle).toHaveAttribute("aria-checked", "true");

  expect(within(row).queryByRole("button", { name: "More actions for org-tool" })).toBeNull();
  expect(within(row).getByText(/set by your organisation/)).toBeInTheDocument();
  expect(within(row).getAllByText("Managed").length).toBeGreaterThan(0);
});

test("switch_enables_and_disables", async () => {
  let alphaOn = true;
  handlers.extPlugins = () =>
    ok(
      list([
        plugin("alpha", { scope: "user", enabled: alphaOn }),
        plugin("beta", { scope: "project", enabled: true, projectPath: "/work/alpha" }),
        plugin("misc", { scope: "other", enabled: true }),
      ]),
    );
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("switch", { name: "alpha" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(1));
  expect(lastAction()).toEqual({
    action: "disable",
    id: "alpha@market",
    scope: "user",
    folder: "/work/alpha",
  });

  alphaOn = false;
  emitChanged("plugins");
  await waitFor(() =>
    expect(screen.getByRole("switch", { name: "alpha" })).toHaveAttribute("aria-checked", "false"),
  );
  fireEvent.click(screen.getByRole("switch", { name: "alpha" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(2));
  expect(lastAction()).toEqual({
    action: "enable",
    id: "alpha@market",
    scope: "user",
    folder: "/work/alpha",
  });

  fireEvent.click(screen.getByRole("switch", { name: "beta" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(3));
  expect(lastAction()).toEqual({
    action: "disable",
    id: "beta@market",
    scope: "project",
    folder: "/work/alpha",
  });

  fireEvent.click(screen.getByRole("switch", { name: "misc" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(4));
  const misc = lastAction() as Record<string, unknown>;
  expect(misc).toEqual({ action: "disable", id: "misc@market", folder: "/work/alpha" });
  expect(misc.scope).toBeUndefined();
});

test("install_menu_scopes_follow_folder", async () => {
  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    ok(list([], withAvailable ? [available("formatter")] : []));

  render(<PluginsPanel {...props({ folder: null })} />);
  await showAvailable();
  fireEvent.click(await screen.findByRole("button", { name: "Install formatter" }));
  const forYou = await screen.findByRole("menuitem", { name: "For you, everywhere" });
  expect(isDisabled(forYou)).toBe(false);
  for (const label of ["For everyone in this folder", "For you, in this folder"]) {
    const item = screen.getByRole("menuitem", { name: label });
    expect(isDisabled(item)).toBe(true);
    expect(item).toHaveAccessibleDescription("Choose a folder first");
    fireEvent.click(item);
  }
  await tick();
  expect(ext.extPluginAction).not.toHaveBeenCalled();

  await chooseScope("formatter", "For you, everywhere");
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(1));
  expect(lastAction()).toEqual({
    action: "install",
    id: "formatter@example-market",
    scope: "user",
    folder: null,
  });

  cleanup();
  render(<PluginsPanel {...props({ folder: "/work/alpha" })} />);
  await showAvailable();
  const scopes: [string, string][] = [
    ["For you, everywhere", "user"],
    ["For everyone in this folder", "project"],
    ["For you, in this folder", "local"],
  ];
  for (const [index, [label, scope]] of scopes.entries()) {
    if (!screen.queryByRole("menuitem", { name: label })) {
      fireEvent.click(await screen.findByRole("button", { name: "Install formatter" }));
    }
    const item = await screen.findByRole("menuitem", { name: label });
    expect(isDisabled(item)).toBe(false);
    fireEvent.click(item);
    await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(index + 2));
    expect(lastAction()).toEqual({
      action: "install",
      id: "formatter@example-market",
      scope,
      folder: "/work/alpha",
    });
  }
});

test("uninstall_project_plugin_offers_turn_off", async () => {
  handlers.extPlugins = () =>
    ok(
      list([
        plugin("beta", { scope: "project", projectPath: "/work/alpha" }),
        plugin("alpha", { scope: "user" }),
      ]),
    );
  render(<PluginsPanel {...props()} />);

  await openMenuItem("beta", "Uninstall…");
  let dialog = await screen.findByRole("dialog");
  expect(within(dialog).getByRole("button", { name: "Turn off for me" })).toBeInTheDocument();
  expect(within(dialog).getByRole("button", { name: "Remove for everyone" })).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

  await openMenuItem("beta", "Uninstall…");
  dialog = await screen.findByRole("dialog");
  pressEscape(dialog);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(ext.extPluginAction).not.toHaveBeenCalled();

  await openMenuItem("beta", "Uninstall…");
  dialog = await screen.findByRole("dialog");
  fireEvent.click(within(dialog).getByRole("button", { name: "Turn off for me" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(1));
  expect(lastAction()).toEqual({
    action: "disable",
    id: "beta@market",
    scope: "local",
    folder: "/work/alpha",
  });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

  await openMenuItem("beta", "Uninstall…");
  dialog = await screen.findByRole("dialog");
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove for everyone" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(2));
  expect(lastAction()).toEqual({
    action: "uninstall",
    id: "beta@market",
    scope: "project",
    folder: "/work/alpha",
  });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

  await openMenuItem("alpha", "Uninstall…");
  dialog = await screen.findByRole("dialog", { name: "Uninstall alpha?" });
  expect(within(dialog).queryByRole("button", { name: "Turn off for me" })).toBeNull();
  fireEvent.click(within(dialog).getByRole("button", { name: "Uninstall" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(3));
  expect(lastAction()).toEqual({
    action: "uninstall",
    id: "alpha@market",
    scope: "user",
    folder: "/work/alpha",
  });
});

test("details_show_cost_and_components", async () => {
  const onOpenTerminal = vi.fn();
  handlers.extPlugins = () =>
    ok(
      list([
        plugin("alpha", {
          id: "alpha@example-market",
          marketplace: "example-market",
          version: "1.2.0",
          scope: "user",
          description: "Helpers for reviews",
        }),
      ]),
    );
  handlers.extPluginDetails = () =>
    ok({
      alwaysOn: 1200,
      components: [
        { kind: "skill", name: "commit", tokens: 300 },
        { kind: "skill", name: "review", tokens: 900 },
        { kind: "mcpServer", name: "demo-echo", tokens: null },
      ],
    });
  render(<PluginsPanel {...props({ onOpenTerminal })} />);

  fireEvent.click(await screen.findByRole("button", { name: "alpha" }));
  const heading = await screen.findByRole("heading", { name: "alpha" });
  expect(heading.tagName).toBe("H3");
  expect(ext.extPluginDetails).toHaveBeenCalledWith("alpha@example-market", "/work/alpha");

  expect(await screen.findByText(/about 1,200 tokens every turn/)).toBeInTheDocument();
  expect(
    screen.getByText("from example-market · 1.2.0 · installed for you, everywhere"),
  ).toBeInTheDocument();
  expect(screen.getAllByText("Helpers for reviews").length).toBeGreaterThan(0);
  expect(screen.getByText("2 skills · 1 MCP server")).toBeInTheDocument();
  expect(componentRow("commit")).toMatch(/300/);
  expect(componentRow("review")).toMatch(/900/);
  expect(componentRow("demo-echo")).not.toMatch(/\d/);
  expect(screen.getByText(/^none$/i)).toBeInTheDocument();
  expect(screen.getByRole("switch", { name: "alpha" })).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Configure in a terminal" }));
  await waitFor(() => expect(ext.extAgentTerminal).toHaveBeenCalledWith("/work/alpha", 100, 30));
  await waitFor(() => expect(onOpenTerminal).toHaveBeenCalledWith("pty-agent", "Agent"));
  expect(toasted(jobs, "In the terminal, type /plugin to configure alpha.")).toBe(true);

  fireEvent.click(screen.getByRole("button", { name: "Back to plugins" }));
  await waitFor(() => expect(screen.getByRole("button", { name: "alpha" })).toHaveFocus());
  expect(screen.queryByRole("heading", { name: "alpha" })).toBeNull();
});

test("cost_absent_says_after_install", async () => {
  handlers.extPlugins = () => ok(list([plugin("alpha", { version: "1.2.0" })]));
  handlers.extPluginDetails = () => ok({ alwaysOn: null, components: [] });
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("button", { name: "alpha" }));
  await screen.findByRole("heading", { name: "alpha" });
  expect(await screen.findByText(/Shown after install/)).toBeInTheDocument();
  expect(screen.queryByText(/tokens every turn/)).toBeNull();
});

test("reload_offer_after_change", async () => {
  handlers.extPlugins = () => ok(list([plugin("alpha", { enabled: false })]));
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "closed"),
    live("k3", "/work/gamma", "running"),
  ]);
  const first = deferred<ReturnType<typeof reloaded>>();
  ext.agentReloadPlugins.mockImplementationOnce(() => first.promise);
  ext.agentReloadPlugins.mockResolvedValue(reloaded(false));
  render(<PluginsPanel {...props()} />);

  expect(screen.queryByText(/Open sessions keep their plugins until they reload/)).toBeNull();
  fireEvent.click(await screen.findByRole("switch", { name: "alpha" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(1));
  expect(lastAction()).toMatchObject({ action: "enable", id: "alpha@market" });

  const banner = await screen.findByText(/Open sessions keep their plugins until they reload\./);
  expect(banner.closest('[role="status"]')).not.toBeNull();
  await tick();
  expect(ext.agentReloadPlugins).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "Reload open sessions" }));
  await waitFor(() => expect(ext.agentReloadPlugins).toHaveBeenCalledTimes(1));
  expect(callsOf("agentReloadPlugins")[0]).toEqual(["k1", false]);
  await tick();
  expect(ext.agentReloadPlugins).toHaveBeenCalledTimes(1);

  await act(async () => first.resolve(reloaded(false)));
  await waitFor(() => expect(ext.agentReloadPlugins).toHaveBeenCalledTimes(2));
  expect(callsOf("agentReloadPlugins")[1]).toEqual(["k3", false]);
  await waitFor(() => expect(toasted(jobs, "Reloaded 2 sessions")).toBe(true));
  expect(ext.agentReloadPlugins).toHaveBeenCalledTimes(2);
  expect(callsOf("agentReloadPlugins").some(([key]) => key === "k2")).toBe(false);
});

test("held_reload_asks_again", async () => {
  handlers.extPlugins = () => ok(list([plugin("alpha", { enabled: false })]));
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "waiting"),
  ]);
  ext.agentReloadPlugins.mockImplementation((key: string) =>
    Promise.resolve(reloaded(key === "k1")),
  );
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("switch", { name: "alpha" }));
  fireEvent.click(await screen.findByRole("button", { name: "Reload open sessions" }));
  expect(
    await screen.findByText(/Reloading would cost one uncached request in 1 session\./),
  ).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Reload anyway" })).toBeInTheDocument();
  await waitFor(() => expect(ext.agentReloadPlugins).toHaveBeenCalledTimes(2));
  fireEvent.click(screen.getByRole("button", { name: "Later" }));
  await waitFor(() => expect(screen.queryByText(/Reloading would cost/)).toBeNull());
  expect(ext.agentReloadPlugins).toHaveBeenCalledTimes(2);
  expect(callsOf("agentReloadPlugins").every(([, force]) => force === false)).toBe(true);

  cleanup();
  ext.agentReloadPlugins.mockClear();
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "waiting"),
    live("k3", "/work/gamma", "ready"),
  ]);
  ext.agentReloadPlugins.mockImplementation((key: string, force: boolean) => {
    if (key === "k3") return Promise.reject("The session is busy; try again when it is idle.");
    return Promise.resolve(reloaded(!force));
  });
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("switch", { name: "alpha" }));
  fireEvent.click(await screen.findByRole("button", { name: "Reload open sessions" }));
  expect(
    await screen.findByText(/Reloading would cost one uncached request in 2 sessions\./),
  ).toBeInTheDocument();
  await waitFor(() =>
    expect(toasted(jobs, "gamma: The session is busy; try again when it is idle.", "error")).toBe(
      true,
    ),
  );
  expect(callsOf("agentReloadPlugins")).toEqual([
    ["k1", false],
    ["k2", false],
    ["k3", false],
  ]);

  fireEvent.click(screen.getByRole("button", { name: "Reload anyway" }));
  await waitFor(() => expect(ext.agentReloadPlugins).toHaveBeenCalledTimes(5));
  expect(callsOf("agentReloadPlugins").slice(3)).toEqual([
    ["k1", true],
    ["k2", true],
  ]);
  await tick();
  expect(ext.agentReloadPlugins).toHaveBeenCalledTimes(5);
});

test("needs_terminal_offers_terminal", async () => {
  const onOpenTerminal = vi.fn();
  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    ok(list([], withAvailable ? [available("formatter")] : []));
  handlers.extPluginAction = () => fail("needsTerminal", NEEDS_TERMINAL);
  render(<PluginsPanel {...props({ folder: null, onOpenTerminal })} />);

  await showAvailable();
  await chooseScope("formatter", "For you, everywhere");
  expect((await screen.findAllByText(NEEDS_TERMINAL)).length).toBeGreaterThan(0);
  expect(screen.queryByText(/Open sessions keep their plugins/)).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Install in a terminal" }));
  await waitFor(() =>
    expect(ext.extInstallInTerminal).toHaveBeenCalledWith(
      "formatter@example-market",
      "user",
      null,
      100,
      30,
    ),
  );
  await waitFor(() =>
    expect(onOpenTerminal).toHaveBeenCalledWith("pty-install", "Install: formatter"),
  );
});

test("available_loads_only_on_request", async () => {
  const p = props({ visible: false });
  const view = render(<PluginsPanel {...p} />);
  await tick();
  expect(ext.extPlugins).not.toHaveBeenCalled();

  view.rerender(<PluginsPanel {...p} visible />);
  await waitFor(() => expect(ext.extPlugins).toHaveBeenCalledTimes(1));
  expect(callsOf("extPlugins")[0]).toEqual(["/work/alpha", false]);

  view.rerender(<PluginsPanel {...p} visible folder="/work/beta" />);
  await waitFor(() => expect(ext.extPlugins).toHaveBeenCalledTimes(2));
  expect(callsOf("extPlugins")[1]).toEqual(["/work/beta", false]);

  emitChanged("plugins");
  await waitFor(() => expect(ext.extPlugins).toHaveBeenCalledTimes(3));
  expect(callsOf("extPlugins")[2]).toEqual(["/work/beta", false]);
  emitChanged("mcp");
  await tick();
  expect(ext.extPlugins).toHaveBeenCalledTimes(3);
  expect(callsOf("extPlugins").every(([, withAvailable]) => withAvailable === false)).toBe(true);

  expect(screen.getByText(/This contacts the plugin directories\./)).toBeInTheDocument();
  const availableCalls = () => callsOf("extPlugins").filter(([, withAvailable]) => withAvailable);
  fireEvent.click(screen.getByRole("button", { name: "Show available plugins" }));
  await waitFor(() => expect(availableCalls()).toHaveLength(1));
  expect(availableCalls()[0]).toEqual(["/work/beta", true]);
  expect(await screen.findByRole("button", { name: "Refresh available plugins" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "Show available plugins" })).toBeNull();

  emitChanged("plugins");
  await waitFor(() => expect(ext.extPlugins).toHaveBeenCalledTimes(5));
  expect(callsOf("extPlugins")[4]).toEqual(["/work/beta", false]);
  expect(availableCalls()).toHaveLength(1);

  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    withAvailable ? fail("timeout", "Timed out after 20 seconds") : ok(list([]));
  fireEvent.click(screen.getByRole("button", { name: "Refresh available plugins" }));
  await waitFor(() => expect(availableCalls()).toHaveLength(2));
  const shown = await screen.findAllByText(/Timed out after 20 seconds/);
  expect(shown.some((el) => el.closest('[role="alert"]') !== null)).toBe(true);
  await waitFor(() => expect(toasted(jobs, "Timed out after 20 seconds", "error")).toBe(true));
});

test("available_list_searchable", async () => {
  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    ok(
      list(
        [plugin("alpha"), plugin("lintkit")],
        withAvailable
          ? [
              available("formatter", { description: "Runs formatters after edits" }),
              available("linter", { description: "Checks style" }),
              available("docs", { description: "Writes LINT reports" }),
            ]
          : [],
      ),
    );
  render(<PluginsPanel {...props()} />);
  await screen.findByRole("button", { name: "alpha" });
  const availableList = await showAvailable();
  await within(availableList).findByRole("button", { name: "Install formatter" });

  const search = screen.getByLabelText("Search plugins");
  const installButton = (name: string) => screen.queryByRole("button", { name: `Install ${name}` });

  fireEvent.change(search, { target: { value: "LINT" } });
  await waitFor(() => expect(installButton("formatter")).toBeNull());
  expect(installButton("linter")).not.toBeNull();
  expect(installButton("docs")).not.toBeNull();
  expect(screen.queryByRole("button", { name: "alpha" })).toBeNull();
  expect(screen.getByRole("button", { name: "lintkit" })).toBeInTheDocument();

  fireEvent.change(search, { target: { value: "after EDITS" } });
  await waitFor(() => expect(installButton("formatter")).not.toBeNull());
  expect(installButton("linter")).toBeNull();
  expect(installButton("docs")).toBeNull();
  expect(screen.queryByRole("button", { name: "lintkit" })).toBeNull();

  fireEvent.change(search, { target: { value: "" } });
  await waitFor(() => expect(installButton("linter")).not.toBeNull());
  expect(installButton("formatter")).not.toBeNull();
  expect(screen.getByRole("button", { name: "alpha" })).toBeInTheDocument();
});

test("text_rendered_inert", async () => {
  const img = "<img src=x onerror=alert(1)>";
  const link = "[a](javascript:x)";
  const script = "<script>alert(1)</script>";
  const rich = "**bold** <b>x</b> https://example.invalid/home";
  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    ok(
      list(
        [plugin("alpha", { errors: [script], description: rich })],
        withAvailable
          ? [
              available("formatter", { description: img }),
              available("linker", { description: link }),
            ]
          : [],
      ),
    );
  const { container } = render(<PluginsPanel {...props()} />);
  await screen.findByRole("button", { name: "alpha" });
  await showAvailable();

  expect(await screen.findByText(img)).toBeInTheDocument();
  expect(screen.getByText(link)).toBeInTheDocument();
  expect(screen.getByText(script)).toBeInTheDocument();
  expect(container.querySelector("img, a, script, iframe")).toBeNull();
  expectNoBrand(container);

  fireEvent.click(screen.getByRole("button", { name: "alpha" }));
  await screen.findByRole("heading", { name: "alpha" });
  expect(screen.getAllByText(rich).length).toBeGreaterThan(0);
  expect(container.querySelector("img, a, script, iframe")).toBeNull();
  expect(markupFrom(container, ["bold", "x"])).toEqual([]);

  cleanup();
  handlers.extMarketplaces = () =>
    ok([
      { name: "<b>m</b>", source: "https://example.invalid/m.json", kind: "url", plugins: null },
    ]);
  const market = render(<MarketplacesPanel {...props()} />);
  expect(await screen.findByText("<b>m</b>")).toBeInTheDocument();
  expect(screen.getByText(/https:\/\/example\.invalid\/m\.json/)).toBeInTheDocument();
  expect(market.container.querySelector("a, img, script, iframe")).toBeNull();
  expect(markupFrom(market.container, ["m"])).toEqual([]);
  expectNoBrand(market.container);
});
