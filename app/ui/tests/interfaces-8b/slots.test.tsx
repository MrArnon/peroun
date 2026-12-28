// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetConfigApi } from "../config-view/mocks";
import { renderView, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";

const state = vi.hoisted(() => {
  let open: () => void = () => {};
  const wait = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { wait, open: () => open(), loads: 0 };
});

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);
vi.mock("../../src/config/OtherAgentsTab", async () => {
  state.loads++;
  await state.wait;
  const OtherAgentsTab = (p: { folder: string | null }) => (
    <p>Fake other agents {p.folder ?? "everywhere"}</p>
  );
  return { OtherAgentsTab, default: OtherAgentsTab };
});

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
});

afterEach(() => {
  cleanup();
});

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));
const read = (rel: string): string => readFileSync(`${src}${rel}`, "utf8");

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

// Modules `from` reaches through static value imports.
const reached = (from: string): Set<string> => {
  const seen = new Set<string>();
  const todo = [from];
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

type SlotProps = { folder: string | null };

test("other_agents_tab_slot_is_lazy", async () => {
  const slot = read("config/OtherAgentsTabSlot.tsx");
  expect(slot, "the slot loads the tab through lazy").toMatch(
    /lazy\(\s*(?:async\s*)?\(\)\s*=>\s*import\(\s*["']\.\/OtherAgentsTab(?:\.tsx)?["']/,
  );
  expect(slot, "the slot imports the tab only lazily").not.toMatch(
    /from\s*["']\.\/OtherAgentsTab(?:\.tsx)?["']/,
  );
  const initial = reached("main.tsx");
  expect(initial.has("App.tsx"), [...initial].join(", ")).toBe(true);
  expect(initial.has("config/OtherAgentsTab.tsx"), "the tab stays out of the first chunk").toBe(
    false,
  );
  expect(initial.has("config/OtherAgentsTabSlot.tsx"), "the slot is the view's").toBe(false);
  const view = reached("config/ConfigView.tsx");
  expect(view.has("config/OtherAgentsTabSlot.tsx"), "the view renders the slot").toBe(true);
  expect(view.has("config/OtherAgentsTab.tsx"), "the view loads the tab lazily").toBe(false);

  await renderView();
  await waitRead();
  const tabs = screen.getAllByRole("tab");
  expect(tabs, "four tabs").toHaveLength(4);
  const other = tabs[3] as HTMLElement;
  expect(other).toHaveAccessibleName("Other agents");
  expect(state.loads, "nothing loads before the tab is chosen").toBe(0);

  fireEvent.click(other);
  await waitFor(() => expect(other).toHaveAttribute("aria-selected", "true"));
  expect(await screen.findByText("Loading…")).toBeInTheDocument();
  await waitFor(() => expect(state.loads).toBe(1));
  expect(screen.getByText("Loading…")).toBeInTheDocument();
  await act(async () => {
    state.open();
  });
  const panel = screen.getByRole("tabpanel");
  expect(await within(panel).findByText(/^Fake other agents /)).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
  cleanup();

  const mod = (await import("../../src/config/OtherAgentsTabSlot")) as unknown as {
    OtherAgentsTabSlot: ComponentType<SlotProps>;
  };
  const { OtherAgentsTabSlot } = mod;
  render(<OtherAgentsTabSlot folder="/fake/work" />);
  expect(await screen.findByText("Fake other agents /fake/work")).toBeInTheDocument();
  cleanup();
  render(<OtherAgentsTabSlot folder={null} />);
  expect(await screen.findByText("Fake other agents everywhere")).toBeInTheDocument();
  expect(state.loads, "the tab loads once").toBe(1);
});
