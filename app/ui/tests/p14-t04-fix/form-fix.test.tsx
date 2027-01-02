import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ProfilesPanel } from "../../src/profiles/ProfilesPanel";
import { resetAccount } from "../p10-account/helpers";
import {
  agentField,
  findAgentField,
  formNamed,
  GATEWAY,
  mountsWhere,
  newForm,
  resetRows,
  rowButton,
  SUBSCRIPTION,
  saveButton,
  settle,
} from "../p14-connections/fixtures";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../p14-connections/fixtures")).apiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p14-connections/fixtures")).accountMock(),
);
vi.mock("../../src/profiles/AccountSignIn", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  default: (await import("../p14-connections/fixtures")).FakeSignIn,
}));
vi.mock("../../src/chat/planLimits/PlanLimitsSlot", async (importOriginal) => {
  const f = await import("../p14-connections/fixtures");
  return {
    ...(await importOriginal<Record<string, unknown>>()),
    PlanLimitsSlot: f.FakePlanLimits,
    default: f.FakePlanLimits,
  };
});

await import("../../src/api");
await import("../../src/profiles/accountApi");

beforeEach(() => {
  resetApi();
  resetAccount();
  localStorage.clear();
  resetRows();
  vi.spyOn(window, "confirm").mockReturnValue(true);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const newProfileButton = () =>
  screen.getAllByRole("button", { name: "New profile" }).find((b) => !b.closest("form"));

for (const saved of [GATEWAY, SUBSCRIPTION]) {
  test(`a_saved_${saved.kind.type}_connection_keeps_its_agent`, async () => {
    render(<ProfilesPanel />);
    await findAgentField(await newForm());
    await act(async () => {
      fireEvent.click(rowButton(saved.name));
    });
    const form = await formNamed(saved.name);
    await settle();
    expect(agentField(form)).toBeNull();
    expect(mountsWhere({ place: "form" }, form)).toEqual([]);
    await act(async () => {
      fireEvent.click(saveButton(form) as HTMLElement);
    });
    await waitFor(() => expect(mocks.profileSave).toHaveBeenCalledTimes(1));
    expect(mocks.profileSave.mock.calls[0][0]).toMatchObject({ id: saved.id, kind: saved.kind });
  });
}

test("a_new_form_opened_from_a_focused_button_takes_focus", async () => {
  render(<ProfilesPanel />);
  await findAgentField(await newForm());
  await act(async () => {
    fireEvent.click(rowButton(GATEWAY.name));
  });
  await formNamed(GATEWAY.name);
  const opener = newProfileButton() as HTMLElement;
  opener.focus();
  expect(document.activeElement).toBe(opener);
  await act(async () => {
    fireEvent.click(opener);
  });
  await waitFor(() => {
    const fresh = screen.getByRole("form", { name: "New profile" });
    expect(document.activeElement).toBe(agentField(fresh));
  });
});
