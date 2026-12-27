// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

const state = vi.hoisted(() => {
  const gate = () => {
    let open: () => void = () => {};
    const wait = new Promise<void>((resolve) => {
      open = resolve;
    });
    return { wait, open: () => open() };
  };
  return {
    gates: { view: gate(), forms: gate(), hook: gate(), diff: gate() },
    loads: { view: 0, forms: 0, hook: 0, diff: 0 },
    menuProps: [] as Record<string, unknown>[],
  };
});

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/ConfigView", async (importOriginal) => {
  state.loads.view++;
  await state.gates.view.wait;
  return importOriginal();
});
vi.mock("../../src/config/ConfigForms", async () => {
  state.loads.forms++;
  await state.gates.forms.wait;
  const ConfigForms = (p: { form: { kind: string }; onDone(saved: boolean): void }) => (
    <button type="button" onClick={() => p.onDone(true)}>
      Fake forms {p.form.kind}
    </button>
  );
  return { ConfigForms, default: ConfigForms };
});
vi.mock("../../src/config/HookEditor", async () => {
  state.loads.hook++;
  await state.gates.hook.wait;
  const HookEditor = (p: { request: { kind: string }; onDone(saved: boolean): void }) => (
    <button type="button" onClick={() => p.onDone(false)}>
      Fake hook editor {p.request.kind}
    </button>
  );
  return { HookEditor, default: HookEditor };
});
vi.mock("../../src/config/ConfigDiff", async () => {
  state.loads.diff++;
  await state.gates.diff.wait;
  const ConfigDiff = (p: {
    preview: { label: string };
    busy: boolean;
    outcome: string | null;
    onSave(): void;
    onCancel(): void;
  }) => (
    <div>
      <p>
        Fake diff {p.preview.label} {p.busy ? "busy" : "idle"} {p.outcome ?? "no outcome"}
      </p>
      <button type="button" onClick={() => p.onSave()}>
        Fake save
      </button>
      <button type="button" onClick={() => p.onCancel()}>
        Fake cancel
      </button>
    </div>
  );
  return { ConfigDiff, default: ConfigDiff };
});
vi.mock("../../src/workspace/session-menu/SessionMenu", async () => {
  const SessionMenu = (p: Record<string, unknown>) => {
    state.menuProps.push(p);
    return <div role="menu" aria-label="Fake session menu" />;
  };
  return { SessionMenu, default: SessionMenu };
});

beforeEach(() => {
  vi.resetModules();
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const activity = () => within(screen.getByRole("navigation", { name: "Activity" }));
const press = (name: string) => fireEvent.click(activity().getByRole("button", { name }));

test("activity_bar_shows_agent_configuration", async () => {
  await renderApp();
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  await act(async () => {});
  const all = activity().getAllByRole("button");
  const plugins = activity().getByRole("button", { name: "Plugins and MCP" });
  const config = activity().getByRole("button", { name: "Agent configuration" });
  expect(all.indexOf(config), "the item follows Plugins and MCP").toBe(all.indexOf(plugins) + 1);
  expect(state.loads.view).toBe(0);

  press("Agent configuration");
  const sidebar = () => within(screen.getByRole("complementary", { name: "Agent configuration" }));
  const loading = await sidebar().findByText("Loading…");
  expect(loading).toHaveAttribute("role", "status");
  await waitFor(() => expect(state.loads.view).toBe(1));
  expect(sidebar().queryByRole("combobox", { name: "Folder" })).not.toBeInTheDocument();

  await act(async () => {
    state.gates.view.open();
  });
  expect(await sidebar().findByRole("combobox", { name: "Folder" })).toBeInTheDocument();
  expect(sidebar().queryByText("Loading…")).not.toBeInTheDocument();
});

test("session_menu_slot_passes_on_restart", async () => {
  mocks.agentList.mockResolvedValue([
    { ...live("k-fake-1", "/fake/work/delta", "ready"), agentSessionId: "s-fake-1" },
  ]);
  await renderApp();
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  if (!screen.queryByRole("complementary", { name: "Sessions" })) press("Sessions");
  const [row] = await screen.findAllByRole("button", { name: /^delta — / });
  fireEvent.contextMenu(row as HTMLElement, { clientX: 40, clientY: 60 });
  await screen.findByRole("menu", { name: "Fake session menu" });
  const props = state.menuProps.at(-1) ?? {};
  expect(typeof props.onRestart, "the menu is handed the workspace's onRestart").toBe("function");
  expect(() => (props.onRestart as (key: string) => void)("k-fake-1")).not.toThrow();
});

type Lazy = "forms" | "hook" | "diff";

async function expectLazy(name: Lazy, show: () => void, loaded: string) {
  expect(state.loads[name], `${name} before rendering`).toBe(0);
  show();
  expect(screen.getByText("Loading…")).toBeInTheDocument();
  await waitFor(() => expect(state.loads[name]).toBe(1));
  expect(screen.getByText("Loading…")).toBeInTheDocument();
  await act(async () => {
    state.gates[name].open();
  });
  expect(await screen.findByText(loaded)).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
}

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));
const read = (rel: string): string => readFileSync(`${src}${rel}`, "utf8");

const overview = { folder: null, levels: [], settings: [], hooks: [] } as unknown;
const target = { level: "user", folder: null };

const renderSlots = async () => {
  state.gates.view.open();
  const { ConfigViewSlot } = (await import("../../src/config/ConfigViewSlot")) as unknown as {
    ConfigViewSlot: ComponentType<{
      folders: { path: string; label: string }[];
      visible: boolean;
      openEditor(path: string): void;
    }>;
  };
  const openEditor = vi.fn();
  render(
    <ConfigViewSlot
      folders={[{ path: "/fake/work", label: "work" }]}
      visible
      openEditor={openEditor}
    />,
  );
  expect(await screen.findByRole("combobox", { name: "Folder" })).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
  cleanup();

  const { ConfigFormsSlot } = (await import("../../src/config/ConfigFormsSlot")) as unknown as {
    ConfigFormsSlot: ComponentType<{ form: unknown; overview: unknown; onDone(s: boolean): void }>;
  };
  const formDone = vi.fn();
  await expectLazy(
    "forms",
    () =>
      render(
        <ConfigFormsSlot form={{ kind: "model", target }} overview={overview} onDone={formDone} />,
      ),
    "Fake forms model",
  );
  fireEvent.click(screen.getByRole("button", { name: "Fake forms model" }));
  expect(formDone.mock.calls).toEqual([[true]]);
  cleanup();

  const { HookEditorSlot } = (await import("../../src/config/HookEditorSlot")) as unknown as {
    HookEditorSlot: ComponentType<{
      request: unknown;
      overview: unknown;
      onDone(s: boolean): void;
    }>;
  };
  const hookDone = vi.fn();
  await expectLazy(
    "hook",
    () =>
      render(
        <HookEditorSlot
          request={{ kind: "edit", hookId: "cfg-1/fake-key" }}
          overview={overview}
          onDone={hookDone}
        />,
      ),
    "Fake hook editor edit",
  );
  fireEvent.click(screen.getByRole("button", { name: "Fake hook editor edit" }));
  expect(hookDone.mock.calls).toEqual([[false]]);
  cleanup();

  const { ConfigDiffSlot } = (await import("../../src/config/ConfigDiffSlot")) as unknown as {
    ConfigDiffSlot: ComponentType<{
      preview: unknown;
      busy: boolean;
      outcome: string | null;
      onSave(): void;
      onCancel(): void;
    }>;
  };
  const onSave = vi.fn();
  const onCancel = vi.fn();
  await expectLazy(
    "diff",
    () =>
      render(
        <ConfigDiffSlot
          preview={{ label: "fake-label" }}
          busy
          outcome="Fake outcome"
          onSave={onSave}
          onCancel={onCancel}
        />,
      ),
    "Fake diff fake-label busy Fake outcome",
  );
  fireEvent.click(screen.getByRole("button", { name: "Fake save" }));
  fireEvent.click(screen.getByRole("button", { name: "Fake cancel" }));
  expect(onSave).toHaveBeenCalledTimes(1);
  expect(onCancel).toHaveBeenCalledTimes(1);
};

const VIEWS = ["ConfigView", "ConfigForms", "HookEditor", "ConfigDiff"];

const IMPORT =
  /(?:^|\n)\s*(?:import|export)\s+(type\s+)?([^;'"]*?)\s*from\s*["']([^"']+)["']|(?:^|\n)\s*import\s+["']([^"']+)["']/g;

const resolve = (from: string, spec: string): string | null => {
  if (!spec.startsWith(".")) return null;
  const dir = from.slice(0, from.lastIndexOf("/") + 1);
  const parts: string[] = [];
  for (const part of `${dir}${spec}`.split("/")) {
    if (part === "..") parts.pop();
    else if (part !== "." && part !== "") parts.push(part);
  }
  const base = parts.join("/");
  for (const c of [base, `${base}.ts`, `${base}.tsx`, `${base}/index.ts`, `${base}/index.tsx`]) {
    if (/\.tsx?$/.test(c) && existsSync(`${src}${c}`)) return c;
  }
  return null;
};

// Modules the first chunk holds: everything `main.tsx` reaches through static value imports.
const initialModules = (): Set<string> => {
  const seen = new Set<string>();
  const todo = ["main.tsx"];
  while (todo.length > 0) {
    const file = todo.pop() as string;
    if (seen.has(file)) continue;
    seen.add(file);
    for (const m of read(file).matchAll(IMPORT)) {
      const [, typeOnly, names, spec, bare] = m;
      if (typeOnly) continue;
      const list = (names ?? "")
        .replace(/[{}]/g, "")
        .split(",")
        .map((s) => s.trim());
      if (!bare && names?.startsWith("{") && list.every((s) => s === "" || s.startsWith("type ")))
        continue;
      const next = resolve(file, (spec ?? bare) as string);
      if (next) todo.push(next);
    }
  }
  return seen;
};

test("config_slots_are_lazy", async () => {
  for (const view of VIEWS) {
    const slot = read(`config/${view}Slot.tsx`);
    const lazyImport = new RegExp(
      `lazy\\(\\s*(?:async\\s*)?\\(\\)\\s*=>\\s*import\\(\\s*["']\\./${view}(?:\\.tsx)?["']`,
    );
    expect(slot, `${view}Slot loads ${view} through lazy`).toMatch(lazyImport);
    expect(slot, `${view}Slot imports ${view} only lazily`).not.toMatch(
      new RegExp(`from\\s*["']\\./${view}(?:\\.tsx)?["']`),
    );
  }

  const initial = initialModules();
  expect(initial.has("App.tsx"), [...initial].join(", ")).toBe(true);
  expect(initial.has("config/ConfigViewSlot.tsx"), "the sidebar holds the view's slot").toBe(true);
  expect(initial.has("config/configApi.ts"), "no initial module imports configApi.ts").toBe(false);
  for (const view of VIEWS) {
    expect(initial.has(`config/${view}.tsx`), `${view} stays out of the first chunk`).toBe(false);
  }

  await renderSlots();
});
