import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MASK, NO_BYPASS_LINE } from "../../src/config/limits";
import type { ConfigTarget, Masked } from "../../src/config/types";
import { FOLDER, overview, plain, settingsView } from "./fixtures";
import {
  api,
  emptyFields,
  expectReviewBlocked,
  findReview,
  fresh,
  noFieldHolds,
  renderForm,
  resetApi,
  reviewButton,
  reviewCall,
  reviewEdits,
  rows,
  section,
  typeAndCommit,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());

beforeEach(resetApi);
afterEach(cleanup);

const target: ConfigTarget = { level: "project", folder: FOLDER };
const ALLOW = ["Bash(fake-tool run:*)", "Read(./fake-docs/**)"];
const ASK = ["Bash(fake-deploy:*)", "WebFetch(domain:fake.test)"];
const DENY = ["Read(./fake-secrets/**)", "Bash(fake-rm:*)"];

function rulesView(over: { allow?: string[]; mode?: string | null } = {}) {
  const entries: Array<[string, Masked]> = [
    ["permissions.allow", plain(over.allow ?? ALLOW)],
    ["permissions.ask", plain(ASK)],
    ["permissions.deny", plain(DENY)],
    ["permissions.additionalDirectories", plain(["/fake/extra-one"])],
  ];
  if (over.mode !== null) entries.push(["permissions.defaultMode", plain(over.mode ?? "plan")]);
  return settingsView("project", entries);
}

async function permissions(view = rulesView()) {
  await renderForm({ kind: "permissions", target }, overview([view]));
  await findReview();
}

const list = (name: "Allow" | "Ask" | "Deny") => section(new RegExp(`^${name}\\b`));
const button = (scope: HTMLElement, name: RegExp) => within(scope).getByRole("button", { name });

test("permission_lists_edit_and_reorder", async () => {
  await permissions();
  expect(reviewButton()).toBeDisabled();
  const levels = within(screen.getByRole("combobox", { name: /level/i })).getAllByRole("option");
  expect(levels[0].textContent).toMatch(/Project/);
  expect(levels.some((o) => /Managed/.test(o.textContent ?? ""))).toBe(false);
  expect(
    rows(list("Allow"))
      .map((r) => r.textContent)
      .join("|"),
  ).toContain(ALLOW[1]);

  fireEvent.click(button(list("Allow"), /^Add rule/));
  typeAndCommit(emptyFields(list("Allow"))[0], "Bash(fake-new:*)");
  const [sentTarget, added, baseHash] = await reviewCall();
  expect(sentTarget).toEqual(target);
  expect(baseHash).toBe("fake-hash-project");
  expect(added).toEqual([
    { op: "insert", path: ["permissions", "allow"], index: 2, value: "Bash(fake-new:*)" },
  ]);

  fresh();
  await permissions();
  fireEvent.click(button(rows(list("Deny"))[1], /^Edit/));
  typeAndCommit(within(list("Deny")).getByDisplayValue(DENY[1]), "Bash(fake-rm-safe:*)");
  expect(await reviewEdits()).toEqual([
    { op: "set", path: ["permissions", "deny", "1"], value: "Bash(fake-rm-safe:*)" },
  ]);

  fresh();
  await permissions();
  fireEvent.click(button(rows(list("Ask"))[1], /^Move up/));
  expect(await reviewEdits()).toEqual([
    { op: "move", path: ["permissions", "ask"], from: 1, to: 0 },
  ]);

  fresh();
  await permissions();
  fireEvent.click(button(rows(list("Allow"))[0], /^Move down/));
  expect(await reviewEdits()).toEqual([
    { op: "move", path: ["permissions", "allow"], from: 0, to: 1 },
  ]);

  fresh();
  await permissions();
  fireEvent.click(button(rows(list("Allow"))[0], /^Remove/));
  await waitFor(() => expect(rows(list("Allow"))).toHaveLength(1));
  expect(await reviewEdits()).toEqual([
    { op: "removeAt", path: ["permissions", "allow"], index: 0 },
  ]);
});

const MASKED_ALLOW = ["Bash(fake-tool run:*)", MASK, "Read(./fake-docs/**)"];

test("masked_rules_move_and_go", async () => {
  await permissions(rulesView({ allow: MASKED_ALLOW }));
  const masked = () => rows(list("Allow"))[1];
  expect(within(masked()).queryByRole("button", { name: /^Edit/ })).toBeNull();
  expect(button(masked(), /^Replace rule/)).toBeInTheDocument();
  noFieldHolds(MASK);
  fireEvent.click(button(masked(), /^Move up/));
  expect(await reviewEdits()).toEqual([
    { op: "move", path: ["permissions", "allow"], from: 1, to: 0 },
  ]);

  fresh();
  await permissions(rulesView({ allow: MASKED_ALLOW }));
  fireEvent.click(button(masked(), /^Remove/));
  expect(await reviewEdits()).toEqual([
    { op: "removeAt", path: ["permissions", "allow"], index: 1 },
  ]);

  fresh();
  await permissions(rulesView({ allow: MASKED_ALLOW }));
  fireEvent.click(button(masked(), /^Replace rule/));
  const field = await waitFor(() => {
    const empty = emptyFields(masked())[0] ?? emptyFields(list("Allow"))[0];
    expect(empty).toBeDefined();
    return empty;
  });
  typeAndCommit(field, "Bash(fake-replaced:*)");
  const edits = await reviewEdits();
  expect(edits).toEqual([
    { op: "replaceHidden", path: ["permissions", "allow", "1"], value: "Bash(fake-replaced:*)" },
  ]);
  expect(JSON.stringify(edits)).not.toContain(MASK);
});

const MODES = ["Not set", "default", "acceptEdits", "plan"];

function modeGroup() {
  const group = screen.getByRole("radiogroup", { name: /default mode/i });
  const radios = within(group).getAllByRole("radio") as HTMLInputElement[];
  expect(radios).toHaveLength(4);
  for (const name of MODES) expect(within(group).getByRole("radio", { name })).toBeInTheDocument();
  expect(within(group).queryByRole("radio", { name: /bypass/i })).toBeNull();
  return { group, radios };
}

test("default_mode_never_offers_bypass", async () => {
  await permissions();
  const { group } = modeGroup();
  expect(within(group).getByRole("radio", { name: "plan" })).toBeChecked();
  fireEvent.click(within(group).getByRole("radio", { name: "acceptEdits" }));
  expect(await reviewEdits()).toEqual([
    { op: "set", path: ["permissions", "defaultMode"], value: "acceptEdits" },
  ]);

  fresh();
  await permissions();
  fireEvent.click(within(modeGroup().group).getByRole("radio", { name: "Not set" }));
  expect(await reviewEdits()).toEqual([{ op: "remove", path: ["permissions", "defaultMode"] }]);

  fresh();
  await permissions(rulesView({ mode: "bypassPermissions" }));
  expect(screen.getByText(NO_BYPASS_LINE)).toBeInTheDocument();
  expect(screen.getAllByText(/bypassPermissions/).length).toBeGreaterThan(0);
  const { radios } = modeGroup();
  for (const radio of radios) expect(radio).not.toBeChecked();
  expect(reviewButton()).toBeDisabled();
  fireEvent.click(button(list("Allow"), /^Add rule/));
  typeAndCommit(emptyFields(list("Allow"))[0], "Bash(fake-new:*)");
  const edits = await reviewEdits();
  expect(edits.some((e) => e.path.includes("defaultMode"))).toBe(false);
  expect(JSON.stringify(edits)).not.toContain("bypassPermissions");
});

const folders = () => section(/extra folders/i);

function addFolderRow() {
  const add = within(folders()).queryByRole("button", { name: /^Add folder/ });
  if (add) fireEvent.click(add);
}

test("extra_folders_through_the_dialog", async () => {
  api.configPickFolder.mockResolvedValue("/fake/extra-two");
  await permissions();
  addFolderRow();
  fireEvent.click(within(folders()).getByRole("button", { name: /^Choose folder…/ }));
  await waitFor(() => expect(api.configPickFolder).toHaveBeenCalledTimes(1));
  await waitFor(() => {
    const shown =
      within(folders()).queryAllByDisplayValue("/fake/extra-two").length +
      within(folders()).queryAllByText("/fake/extra-two").length;
    expect(shown).toBeGreaterThan(0);
  });
  expect(await reviewEdits()).toEqual([
    {
      op: "insert",
      path: ["permissions", "additionalDirectories"],
      index: 1,
      value: "/fake/extra-two",
    },
  ]);

  fresh();
  await permissions();
  addFolderRow();
  const field = emptyFields(folders())[0];
  expect(field).toBeDefined();
  typeAndCommit(field, "fake/relative/dir");
  expect((await within(folders()).findAllByText(/absolute/i)).length).toBeGreaterThan(0);
  await expectReviewBlocked();
  expect(JSON.stringify(api.configPreview.mock.calls)).not.toContain("fake/relative/dir");
});
