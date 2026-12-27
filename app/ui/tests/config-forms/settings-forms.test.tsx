import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { BUILT_IN_STYLES, MASK } from "../../src/config/limits";
import type { ConfigTarget, FormKind, Masked } from "../../src/config/types";
import { applyEdits, item, overview, partly, plain, settingsView } from "./fixtures";
import {
  findReview,
  fresh,
  noFieldHolds,
  renderForm,
  resetApi,
  reviewButton,
  reviewEdits,
  typeInto,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());

beforeEach(resetApi);
afterEach(cleanup);

const target: ConfigTarget = { level: "user", folder: null };

async function form(
  kind: FormKind,
  rows: Array<[string, Masked]>,
  items = [] as ReturnType<typeof item>[],
) {
  const view = settingsView("user", rows);
  await renderForm({ kind, target }, overview([view], { folder: null, items }));
  await findReview();
}

function notSet() {
  return (
    screen.queryByRole("radio", { name: "Not set" }) ??
    screen.queryByRole("checkbox", { name: "Not set" }) ??
    screen.getByRole("button", { name: "Not set" })
  );
}

const STATUS: Array<[string, Masked]> = [
  ["statusLine.type", plain("command")],
  ["statusLine.command", plain("fake-status --short")],
  ["statusLine.padding", plain(1)],
];

test("model_and_status_line_forms", async () => {
  await form("model", [["model", plain("fake-model-a")]]);
  const model = screen.getByRole("textbox", { name: /model/i });
  expect(model).toHaveValue("fake-model-a");
  expect(reviewButton()).toBeDisabled();
  typeInto(model, "fake-model-b");
  expect(await reviewEdits()).toEqual([{ op: "set", path: ["model"], value: "fake-model-b" }]);

  fresh();
  await form("model", [["model", plain("fake-model-a")]]);
  fireEvent.click(notSet());
  expect(await reviewEdits()).toEqual([{ op: "remove", path: ["model"] }]);

  fresh();
  await form("statusLine", STATUS);
  const command = screen.getByRole("textbox", { name: /command/i });
  expect(command).toHaveValue("fake-status --short");
  typeInto(command, "fake-status --long\nfake-second-line");
  typeInto(screen.getByRole("spinbutton", { name: /padding/i }), "2");
  const edits = await reviewEdits();
  expect(edits.every((e) => e.op === "set")).toBe(true);
  const base = { statusLine: { type: "command", command: "fake-status --short", padding: 1 } };
  expect(applyEdits(base, edits)).toEqual({
    statusLine: { type: "command", command: "fake-status --long\nfake-second-line", padding: 2 },
  });

  fresh();
  await form("statusLine", STATUS);
  fireEvent.click(notSet());
  expect(await reviewEdits()).toEqual([{ op: "remove", path: ["statusLine"] }]);

  fresh();
  const masked = "fake-status --token •••";
  await form("statusLine", [
    ["statusLine.type", plain("command")],
    ["statusLine.command", partly(masked)],
  ]);
  expect(screen.getByText(masked)).toBeInTheDocument();
  noFieldHolds(MASK);
  fireEvent.click(screen.getByRole("button", { name: /^Replace command/ }));
  typeInto(await screen.findByRole("textbox", { name: /command/i }), "fake-status --plain");
  expect(await reviewEdits()).toEqual([
    { op: "replaceHidden", path: ["statusLine", "command"], value: "fake-status --plain" },
  ]);
});

const STYLE_ITEMS = [
  item("cfg-style-1", "user", "outputStyle", "fake-terse"),
  item("cfg-style-2", "managed", "outputStyle", "fake-verbose"),
];

function styleSelect() {
  return screen.getByRole("combobox", { name: /output style/i }) as HTMLSelectElement;
}

function choose(select: HTMLSelectElement, label: string) {
  const option = within(select).getByRole("option", { name: label }) as HTMLOptionElement;
  fireEvent.change(select, { target: { value: option.value } });
}

test("output_style_offers_found_and_built_in", async () => {
  await form("outputStyle", [["outputStyle", plain("Learning")]], STYLE_ITEMS);
  const select = styleSelect();
  const names = within(select)
    .getAllByRole("option")
    .map((o) => o.textContent);
  for (const name of [...BUILT_IN_STYLES, "fake-terse", "fake-verbose", "Not set"]) {
    expect(names).toContain(name);
  }
  expect(new Set(names).size).toBe(names.length);
  expect(
    (within(select).getByRole("option", { name: "Learning" }) as HTMLOptionElement).selected,
  ).toBe(true);
  expect(reviewButton()).toBeDisabled();
  choose(select, "fake-verbose");
  expect(await reviewEdits()).toEqual([
    { op: "set", path: ["outputStyle"], value: "fake-verbose" },
  ]);

  fresh();
  await form("outputStyle", [["outputStyle", plain("Learning")]], STYLE_ITEMS);
  choose(styleSelect(), "Not set");
  expect(await reviewEdits()).toEqual([{ op: "remove", path: ["outputStyle"] }]);

  fresh();
  await form("outputStyle", [], STYLE_ITEMS);
  expect(
    (within(styleSelect()).getByRole("option", { name: "Not set" }) as HTMLOptionElement).selected,
  ).toBe(true);
  choose(styleSelect(), BUILT_IN_STYLES[0]);
  expect(await reviewEdits()).toEqual([
    { op: "set", path: ["outputStyle"], value: BUILT_IN_STYLES[0] },
  ]);
});
