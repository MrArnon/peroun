import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ProfilesPanel } from "../../src/profiles/ProfilesPanel";
import { account, resetAccount } from "../p10-account/helpers";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

// Loaded now, so its mock's reset does not land inside a test.
await import("../../src/profiles/accountApi");

const inherit = {
  id: "inherit",
  name: "Use my settings",
  kind: { type: "inherit" as const },
  models: null,
  hasSecret: false,
};
const gateway = {
  id: "g1",
  name: "Fake gateway",
  kind: { type: "gateway" as const, baseUrl: "https://gateway.example.test" },
  models: null,
  hasSecret: false,
};

beforeEach(() => {
  resetApi();
  resetAccount();
  localStorage.clear();
  mocks.profilesList.mockResolvedValue([inherit, gateway]);
  let chosen = "inherit";
  account.profilesDefaultGet = vi.fn(() => Promise.resolve(chosen));
  account.profilesDefaultSet = vi.fn((id: string) => {
    chosen = id;
    return Promise.resolve();
  });
});

afterEach(() => cleanup());

test("make_default_hands_focus_to_the_row_name", async () => {
  render(<ProfilesPanel />);
  const name = await screen.findByRole("button", { name: gateway.name });
  const make = await waitFor(() => {
    const b = screen
      .getAllByRole("button", { name: /Make default/ })
      .find((el) => el.getAttribute("aria-describedby") === name.id);
    if (!b) throw new Error("no Make default for the gateway");
    return b;
  });
  act(() => make.focus());
  await act(async () => {
    fireEvent.click(make);
  });
  await waitFor(() => expect(make.isConnected).toBe(false));
  await waitFor(() => expect(document.activeElement).toBe(name));
});
