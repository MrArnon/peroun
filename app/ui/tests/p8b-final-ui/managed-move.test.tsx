import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Masked } from "../../src/config/types";
import { hidden, overview, preview, settingsView } from "../config-forms/fixtures";
import { findReview, renderForm, rowWith, typeInto } from "../config-forms/helpers";
import { api, MOVE_PREVIEW_ID, PROFILE, SETTINGS_ID } from "../config-samples/helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-samples/helpers")).configApiMock(),
);

beforeEach(async () => (await import("../config-samples/helpers")).resetApi());
afterEach(cleanup);

const MOVE = /^Move to a connection profile/;
const ROWS: Array<[string, Masked]> = [
  ["env.ANTHROPIC_API_KEY", hidden()],
  ["env.ANTHROPIC_AUTH_TOKEN", hidden()],
];

// The managed file is never written: the form opens on the first writable level instead.
test("a managed target on an unruled overview offers no move of the managed file", async () => {
  api.configMoveKey.mockResolvedValue(preview({ previewId: MOVE_PREVIEW_ID }));
  const views = (["managed", "user"] as const).map((level) => settingsView(level, ROWS));
  await renderForm(
    { kind: "environment", target: { level: "managed", folder: null } },
    overview(views, { folder: null }),
  );
  await findReview();

  const level = screen.getByRole("combobox", { name: "Level" }) as HTMLSelectElement;
  expect(level.value).toBe("user");
  expect(Array.from(level.options).map((o) => o.value)).not.toContain("managed");

  const move = within(rowWith("ANTHROPIC_API_KEY")).getByRole("button", { name: MOVE });
  fireEvent.click(move);
  const field = await screen.findByRole("textbox", { name: /Profile name/ });
  typeInto(field, PROFILE);
  const reviews = screen.getAllByRole("button", { name: /^Review/ });
  const enabled = reviews.filter((b) => !(b as HTMLButtonElement).disabled);
  for (const b of enabled) fireEvent.click(b);
  await waitFor(() => expect(api.configMoveKey).toHaveBeenCalled());
  for (const [itemId] of api.configMoveKey.mock.calls) expect(itemId).toBe(SETTINGS_ID);
  expect(api.configMoveKey).not.toHaveBeenCalledWith(
    "cfg-settings-managed",
    expect.anything(),
    expect.anything(),
  );
});
