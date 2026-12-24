import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

const saved = {
  id: "g1",
  name: "Work gateway",
  kind: { type: "gateway" as const, baseUrl: "https://gateway.example.test" },
  models: null,
  hasSecret: false,
};

vi.mock("../../src/api", () => ({
  profilesList: vi.fn(async () => [saved]),
  profileSave: vi.fn(async () => undefined),
  profileDelete: vi.fn(async () => undefined),
}));

const { ProfilesPanel } = await import("../../src/profiles/ProfilesPanel");

afterEach(cleanup);

test("new_profile_form_has_a_visible_heading", async () => {
  render(<ProfilesPanel />);
  expect(await screen.findByRole("heading", { name: "New profile" })).toBeVisible();
  expect(screen.getByRole("form", { name: "New profile" })).toBeInTheDocument();
});

test("new_profile_button_clears_the_form_and_focuses_the_name", async () => {
  render(<ProfilesPanel />);
  const name = (await screen.findByLabelText(/^Name/)) as HTMLInputElement;
  expect(document.activeElement).not.toBe(name);
  fireEvent.change(name, { target: { value: "Half typed" } });

  fireEvent.click(screen.getByRole("button", { name: "New profile" }));

  const fresh = screen.getByLabelText(/^Name/) as HTMLInputElement;
  expect(fresh.value).toBe("");
  await waitFor(() => expect(document.activeElement).toBe(fresh));
});

test("new_profile_button_leaves_an_open_profile_for_a_blank_form", async () => {
  render(<ProfilesPanel />);
  fireEvent.click(await screen.findByRole("button", { name: "Work gateway" }));
  expect((screen.getByLabelText(/^Name/) as HTMLInputElement).value).toBe("Work gateway");
  expect(screen.queryByRole("heading", { name: "New profile" })).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "New profile" }));

  expect(screen.getByRole("heading", { name: "New profile" })).toBeVisible();
  const name = screen.getByLabelText(/^Name/) as HTMLInputElement;
  expect(name.value).toBe("");
  await waitFor(() => expect(document.activeElement).toBe(name));
});
