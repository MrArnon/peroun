import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  agentsApi,
  api,
  CUSTOM,
  customRow,
  follows,
  innermostAll,
  list,
  ROW_A,
  ROW_B,
  renderSettings,
  resetMocks,
  textNodes,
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

const type = (el: Element, value: string) => fireEvent.change(el, { target: { value } });

const form = () => {
  const dialog = screen.getByRole("dialog");
  return {
    dialog,
    name: within(dialog).getByRole("textbox", { name: "Name" }),
    args: within(dialog).getByRole("textbox", { name: "Arguments" }),
  };
};

const openAdd = async () => {
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Add agent…" })));
  const opened = form();
  expect(opened.dialog).toHaveAccessibleName();
  expect(opened.dialog.contains(document.activeElement)).toBe(true);
  return opened;
};

const addButton = (dialog: HTMLElement) =>
  within(dialog).getByRole("button", { name: "Choose program and add" });

const CUSTOM_TWO = {
  ...CUSTOM,
  id: "custom-2",
  name: "Fake custom two",
  command: "/fake/bin/fake-two --fake-one --fake-two",
  found: "/fake/bin/fake-two",
};

test("add_custom_sends_name_and_args", async () => {
  await renderSettings();
  let f = await openAdd();
  type(f.name, "Fake custom two");
  type(f.args, "--fake-one\n\n--fake-two\n");
  agentsApi.agentsAddCustom.mockResolvedValueOnce(CUSTOM_TWO);
  api.agentsList.mockResolvedValue(list([ROW_A, ROW_B, CUSTOM, CUSTOM_TWO]));
  await act(async () => fireEvent.click(addButton(f.dialog)));
  expect(agentsApi.agentsAddCustom).toHaveBeenCalledWith("Fake custom two", [
    "--fake-one",
    "--fake-two",
  ]);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitShown("Fake custom two");
  expect(innermostAll("Fake custom two")).toHaveLength(1);

  f = await openAdd();
  type(f.name, "Fake custom three");
  type(f.args, "--fake-three");
  agentsApi.agentsAddCustom.mockResolvedValueOnce(null);
  await act(async () => fireEvent.click(addButton(f.dialog)));
  expect(agentsApi.agentsAddCustom).toHaveBeenLastCalledWith("Fake custom three", ["--fake-three"]);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(innermostAll("Fake custom three")).toHaveLength(0);
});

const labelOf = (field: HTMLElement): Node => {
  const labels = (field as HTMLInputElement).labels;
  if (labels && labels.length > 0) return labels[0];
  const by = field.getAttribute("aria-labelledby");
  const el = by ? document.getElementById(by.split(" ")[0]) : null;
  return el ?? field;
};

const many = (n: number) => Array.from({ length: n }, (_, i) => `--fake-${i + 1}`).join("\n");

const CASES: { what: string; field: "name" | "args"; name: string; args: string }[] = [
  { what: "a name of 101 characters", field: "name", name: "n".repeat(101), args: "--fake" },
  { what: "33 lines", field: "args", name: "Fake ok", args: many(33) },
  { what: "a line of 1,025 characters", field: "args", name: "Fake ok", args: "a".repeat(1025) },
  { what: "U+202E in the name", field: "name", name: "Fake\u202Ename", args: "--fake" },
  { what: "U+202E in a line", field: "args", name: "Fake ok", args: "--fake\n--fa\u202Eke" },
];

test("custom_args_are_validated_before_sending", async () => {
  for (const c of CASES) {
    resetMocks();
    await renderSettings();
    const f = await openAdd();
    const baseline = new Set(textNodes(f.dialog).map((n) => n.textContent));
    type(f.name, c.name);
    type(f.args, c.args);
    await act(async () => fireEvent.click(addButton(f.dialog)));

    const added = await waitFor(() => {
      const fresh = textNodes(f.dialog).filter((n) => !baseline.has(n.textContent));
      expect(fresh.length, c.what).toBeGreaterThan(0);
      return fresh;
    });
    const nameLabel = labelOf(f.name);
    const argsLabel = labelOf(f.args);
    for (const node of added) {
      if (c.field === "name") {
        expect(follows(nameLabel, node), c.what).toBe(true);
        expect(follows(node, argsLabel), c.what).toBe(true);
      } else {
        expect(follows(argsLabel, node), c.what).toBe(true);
      }
    }
    expect(agentsApi.agentsAddCustom, c.what).not.toHaveBeenCalled();
    cleanup();
  }

  resetMocks();
  await renderSettings();
  const f = await openAdd();
  const longest = ["a".repeat(1024), ...many(31).split("\n")];
  type(f.name, "n".repeat(100));
  type(f.args, longest.join("\n"));
  agentsApi.agentsAddCustom.mockResolvedValueOnce(null);
  await act(async () => fireEvent.click(addButton(f.dialog)));
  expect(agentsApi.agentsAddCustom).toHaveBeenCalledWith("n".repeat(100), longest);
});

const RENAMED = { ...CUSTOM, name: "Fake custom renamed" };

test("edit_and_remove_custom", async () => {
  await renderSettings();
  await act(async () =>
    fireEvent.click(within(customRow(CUSTOM)).getByRole("button", { name: "Edit" })),
  );
  const f = form();
  expect(f.name).toHaveValue("Fake custom one");
  type(f.name, "Fake custom renamed");
  type(f.args, "--fake-flag\n\n--fake-new");
  const save = within(f.dialog)
    .getAllByRole("button")
    .filter((b) => {
      const label = b.getAttribute("aria-label") ?? b.textContent ?? "";
      return !/cancel|close/i.test(label) && !b.hasAttribute("disabled");
    });
  expect(save).toHaveLength(1);
  agentsApi.agentsUpdateCustom.mockResolvedValueOnce(RENAMED);
  api.agentsList.mockResolvedValue(list([ROW_A, ROW_B, RENAMED]));
  await act(async () => fireEvent.click(save[0]));
  expect(agentsApi.agentsUpdateCustom).toHaveBeenCalledWith("custom-1", "Fake custom renamed", [
    "--fake-flag",
    "--fake-new",
  ]);
  expect(agentsApi.agentsAddCustom).not.toHaveBeenCalled();
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitShown("Fake custom renamed");
  await waitFor(() => expect(api.agentsList).toHaveBeenCalledTimes(2));

  const removeIn = (scope: HTMLElement) => within(scope).getByRole("button", { name: "Remove" });
  await act(async () => fireEvent.click(removeIn(customRow(RENAMED))));
  await waitShown("Remove Fake custom renamed?");
  expect(agentsApi.agentsRemoveCustom).not.toHaveBeenCalled();
  const ask = () => {
    const at = innermostAll("Remove Fake custom renamed?")[0];
    let el: HTMLElement | null = at;
    while (el && within(el).queryAllByRole("button", { name: "Cancel" }).length === 0) {
      el = el.parentElement;
    }
    if (!el) throw new Error("no confirmation with Cancel");
    return el;
  };
  await act(async () => fireEvent.click(within(ask()).getByRole("button", { name: "Cancel" })));
  await waitFor(() => expect(innermostAll("Remove Fake custom renamed?")).toHaveLength(0));
  expect(agentsApi.agentsRemoveCustom).not.toHaveBeenCalled();

  await act(async () => fireEvent.click(removeIn(customRow(RENAMED))));
  await waitShown("Remove Fake custom renamed?");
  agentsApi.agentsRemoveCustom.mockResolvedValueOnce(undefined);
  api.agentsList.mockResolvedValue(list([ROW_A, ROW_B]));
  const confirm = within(ask()).getAllByRole("button", { name: "Remove" });
  await act(async () => fireEvent.click(confirm[confirm.length - 1]));
  expect(agentsApi.agentsRemoveCustom).toHaveBeenCalledWith("custom-1");
  await waitFor(() => expect(api.agentsList).toHaveBeenCalledTimes(3));
  await waitFor(() => expect(innermostAll("Fake custom renamed")).toHaveLength(0));
});
