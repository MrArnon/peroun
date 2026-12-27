import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ConfigFormsSlot } from "../../src/config/ConfigFormsSlot";
import { MASK } from "../../src/config/limits";
import type { ConfigOverview, FormRequest, Masked, SettingsView } from "../../src/config/types";
import { hidden, overview, partly, plain, preview, settingsView } from "./fixtures";
import {
  api,
  findReview,
  findReviewDialog,
  renderForm,
  resetApi,
  reviewButton,
  reviewEdits,
  typeInto,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());

beforeEach(resetApi);
afterEach(cleanup);

const target = { level: "user", folder: null } as const;
const at = (view: SettingsView): ConfigOverview => overview([view], { folder: null });

async function form(kind: FormRequest["kind"], rows: Array<[string, Masked]>) {
  await renderForm({ kind, target } as FormRequest, at(settingsView("user", rows)));
  await findReview();
}

test("edits go out with the hash they were made on; Review again takes the latest", async () => {
  const form: FormRequest = { kind: "model", target };
  const first = at(settingsView("user", [["model", plain("fake-model-a")]]));
  const later = at(
    settingsView("user", [["model", plain("fake-model-c")]], { baseHash: "fake-hash-later" }),
  );
  const onDone = vi.fn();
  const view = render(<ConfigFormsSlot form={form} overview={first} onDone={onDone} />);
  typeInto(await screen.findByRole("textbox", { name: /model/i }), "fake-model-b");
  view.rerender(<ConfigFormsSlot form={form} overview={later} onDone={onDone} />);
  expect(screen.getByRole("textbox", { name: /model/i })).toHaveValue("fake-model-b");

  api.configSave.mockResolvedValueOnce({ kind: "conflict" });
  api.configPreview.mockResolvedValue(preview({ previewId: "fake-preview-1" }));
  fireEvent.click(reviewButton());
  await waitFor(() => expect(api.configPreview).toHaveBeenCalledTimes(1));
  expect(api.configPreview.mock.calls[0][2]).toBe("fake-hash-user");

  fireEvent.click(within(await findReviewDialog()).getByRole("button", { name: "Save" }));
  const again = await screen.findByRole("button", { name: "Review again" });
  fireEvent.click(again);
  await waitFor(() => expect(api.configPreview).toHaveBeenCalledTimes(2));
  expect(api.configPreview.mock.calls[1]).toEqual([
    target,
    [{ op: "set", path: ["model"], value: "fake-model-b" }],
    "fake-hash-later",
  ]);

  fireEvent.click(within(await findReviewDialog()).getByRole("button", { name: "Cancel" }));
  fireEvent.click(reviewButton());
  await waitFor(() => expect(api.configPreview).toHaveBeenCalledTimes(3));
  expect(api.configPreview.mock.calls[2][2]).toBe("fake-hash-later");
});

test("a level whose problem goes away shows its form", async () => {
  const form: FormRequest = { kind: "model", target };
  const broken = at(settingsView("user", [], { problem: "Fake parse problem" }));
  const fixed = at(settingsView("user", [["model", plain("fake-model-a")]]));
  const view = render(<ConfigFormsSlot form={form} overview={broken} onDone={vi.fn()} />);
  expect(await screen.findByText("Fake parse problem")).toBeInTheDocument();
  view.rerender(<ConfigFormsSlot form={form} overview={fixed} onDone={vi.fn()} />);
  expect(await screen.findByRole("textbox", { name: /model/i })).toHaveValue("fake-model-a");
});

test("padding is checked when a command is typed", async () => {
  await form("statusLine", []);
  fireEvent.click(screen.getByRole("checkbox", { name: "Not set" }));
  typeInto(screen.getByRole("textbox", { name: "Command" }), "fake-status");
  typeInto(screen.getByRole("spinbutton", { name: "Padding" }), "25");
  expect(screen.getByRole("alert")).toHaveTextContent(/whole number/);
  expect(reviewButton()).toBeDisabled();
  typeInto(screen.getByRole("spinbutton", { name: "Padding" }), "1.5");
  expect(reviewButton()).toBeDisabled();
  typeInto(screen.getByRole("spinbutton", { name: "Padding" }), "2");
  expect(await reviewEdits()).toEqual([
    {
      op: "set",
      path: ["statusLine"],
      value: { type: "command", command: "fake-status", padding: 2 },
    },
  ]);
});

test("a masked output style can be removed or replaced", async () => {
  await form("outputStyle", [["outputStyle", partly(`fake-${MASK}`)]]);
  const select = screen.getByRole("combobox", { name: "Output style" });
  expect(reviewButton()).toBeDisabled();
  fireEvent.change(select, { target: { value: "" } });
  expect(await reviewEdits()).toEqual([{ op: "remove", path: ["outputStyle"] }]);

  cleanup();
  resetApi();
  await form("outputStyle", [["outputStyle", partly(`fake-${MASK}`)]]);
  fireEvent.change(screen.getByRole("combobox", { name: "Output style" }), {
    target: { value: "Learning" },
  });
  expect(await reviewEdits()).toEqual([
    { op: "replaceHidden", path: ["outputStyle"], value: "Learning" },
  ]);
});

test("row buttons name their row", async () => {
  await form("permissions", [["permissions.allow", plain(["Bash(fake-a)", MASK])]]);
  for (const verb of ["Edit", "Remove", "Move down"]) {
    expect(screen.getByRole("button", { name: `${verb}: Bash(fake-a)` })).toBeInTheDocument();
  }
  expect(screen.getByRole("button", { name: "Replace rule: hidden rule 2" })).toBeInTheDocument();

  cleanup();
  resetApi();
  await form("environment", [
    ["env.FAKE_A", plain("fake-a")],
    ["env.FAKE_B", hidden()],
  ]);
  expect(screen.getByRole("button", { name: "Remove: FAKE_A" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Replace value: FAKE_B" })).toBeInTheDocument();
});

test("a wholly hidden environment cannot be added to", async () => {
  await form("environment", [["env", hidden()]]);
  expect(screen.getByText("Hidden; replace it outside the forms")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /^Add variable/ })).toBeNull();
  expect(reviewButton()).toBeDisabled();
});
