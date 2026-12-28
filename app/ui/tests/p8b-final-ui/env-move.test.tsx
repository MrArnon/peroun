import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MAX_PROFILE_NAME_CHARS } from "../../src/config/limits";
import { hidden, overview, settingsView } from "../config-forms/fixtures";
import { findReview, renderForm, rowWith, typeInto } from "../config-forms/helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-samples/helpers")).configApiMock(),
);

beforeEach(async () => (await import("../config-samples/helpers")).resetApi());
afterEach(cleanup);

async function openMove() {
  const views = (["managed", "user"] as const).map((level) =>
    settingsView(level, [["env.ANTHROPIC_API_KEY", hidden()]]),
  );
  await renderForm(
    { kind: "environment", target: { level: "user", folder: null } },
    overview(views, { folder: null }),
  );
  await findReview();
  const move = within(rowWith("ANTHROPIC_API_KEY")).getByRole("button", {
    name: /^Move to a connection profile/,
  });
  expect(move).not.toHaveAttribute("aria-controls");
  fireEvent.click(move);
  const field = await screen.findByRole("textbox", { name: /Profile name/ });
  return { move, field };
}

test("the move button controls the open profile field", async () => {
  const { move, field } = await openMove();
  expect(move).toHaveAttribute("aria-expanded", "true");
  const controlled = document.getElementById(move.getAttribute("aria-controls") ?? "");
  expect(controlled?.contains(field)).toBe(true);
});

test("the profile name is described by its count and its error", async () => {
  const { field } = await openMove();
  typeInto(field, "x".repeat(MAX_PROFILE_NAME_CHARS + 1));
  expect(field).toHaveAccessibleDescription(
    new RegExp(`${MAX_PROFILE_NAME_CHARS + 1}/${MAX_PROFILE_NAME_CHARS}.*characters`),
  );
  typeInto(field, "fake-profile");
  expect(field).toHaveAccessibleDescription(`12/${MAX_PROFILE_NAME_CHARS}`);
});
