import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { overview, plain, settingsView } from "./fixtures";
import {
  api,
  emptyFields,
  renderView,
  resetApi,
  reviewButton,
  section,
  typeAndCommit,
} from "./helpers";

const loads = vi.hoisted(() => ({ forms: 0, diff: 0 }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());
vi.mock("../../src/config/ConfigForms", async (importOriginal) => {
  loads.forms++;
  return importOriginal();
});
vi.mock("../../src/config/ConfigDiff", async (importOriginal) => {
  loads.diff++;
  return importOriginal();
});

beforeEach(() => {
  resetApi();
  localStorage.clear();
  sessionStorage.clear();
  api.configOverview.mockResolvedValue(
    overview([settingsView("user", [["permissions.allow", plain(["Bash(fake-tool:*)"])]])], {
      folder: null,
    }),
  );
});
afterEach(cleanup);

test("forms_and_review_are_lazy", async () => {
  await renderView();
  const edits = await screen.findAllByRole("button", { name: /^Edit/ });
  expect(loads).toEqual({ forms: 0, diff: 0 });

  fireEvent.click(edits[0]);
  await screen.findByRole("button", { name: /^Review$/ });
  expect(loads.forms).toBe(1);
  expect(loads.diff).toBe(0);

  const allow = section(/^Allow\b/);
  fireEvent.click(within(allow).getByRole("button", { name: /^Add rule/ }));
  typeAndCommit(emptyFields(allow)[0], "Bash(fake-new:*)");
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  fireEvent.click(reviewButton());
  await screen.findByRole("dialog", { name: /^Review changes to/ });
  expect(loads).toEqual({ forms: 1, diff: 1 });
});
