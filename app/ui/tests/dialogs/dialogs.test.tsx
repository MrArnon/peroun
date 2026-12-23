import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { ProfileForm } from "../../src/profiles/ProfileForm";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

beforeEach(() => {
  resetApi();
  mocks.knownRepos.mockResolvedValue(["/work/newest", "/work/older"]);
});

afterEach(cleanup);

const saved = {
  id: "g1",
  name: "Work gateway",
  kind: { type: "gateway" as const, baseUrl: "https://gateway.example.test" },
  models: null,
  hasSecret: false,
};

const openDialog = async () => {
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/older" });
  return dialog;
};

const describedText = (el: HTMLElement) => {
  const ids = (el.getAttribute("aria-describedby") ?? "").split(/\s+/).filter(Boolean);
  return ids
    .map((id) => document.getElementById(id)?.textContent?.trim() ?? "")
    .join(" ")
    .trim();
};

const primaries = (root: HTMLElement) =>
  Array.from(root.querySelectorAll<HTMLElement>('[data-variant="primary"]'));

test("dialog_fields_have_labels_and_help", async () => {
  const dialog = await openDialog();
  expect(within(dialog).getAllByRole("group").length).toBeGreaterThan(0);
  const fields = [
    within(dialog).getByRole("combobox", { name: "Repository" }),
    within(dialog).getByRole("combobox", { name: "Permission mode" }),
    within(dialog).getByRole("combobox", { name: "Profile" }),
    within(dialog).getByRole("checkbox", { name: "Use a worktree" }),
  ];
  for (const field of fields) {
    expect(describedText(field)).not.toBe("");
  }

  cleanup();
  const { container } = render(<ProfileForm profile={saved} onSave={vi.fn()} />);
  expect(within(container).getAllByRole("group").length).toBeGreaterThan(0);
  expect(describedText(screen.getByLabelText("Name"))).not.toBe("");
  expect(describedText(screen.getByLabelText("API key"))).not.toBe("");
});

test("inline_validation_messages", async () => {
  const dialog = await openDialog();
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Use a worktree" }));
  const description = await within(dialog).findByRole("textbox", { name: "Description" });
  expect(description).not.toHaveAttribute("aria-invalid", "true");

  fireEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  await waitFor(() => expect(description).toHaveAttribute("aria-invalid", "true"));
  expect(describedText(description)).not.toBe("");
  expect(mocks.worktreeCreate).not.toHaveBeenCalled();
  expect(mocks.agentStart).not.toHaveBeenCalled();

  cleanup();
  const onSave = vi.fn();
  render(<ProfileForm profile={saved} onSave={onSave} />);
  const name = screen.getByLabelText("Name");
  expect(name).not.toHaveAttribute("aria-invalid", "true");
  fireEvent.change(name, { target: { value: "" } });
  fireEvent.click(screen.getByRole("button", { name: /save/i }));
  await waitFor(() =>
    expect(screen.getByLabelText("Name")).toHaveAttribute("aria-invalid", "true"),
  );
  expect(describedText(screen.getByLabelText("Name"))).not.toBe("");
  expect(onSave).not.toHaveBeenCalled();
});

test("one_primary_button_per_dialog", async () => {
  const dialog = await openDialog();
  const dialogPrimaries = primaries(dialog);
  expect(dialogPrimaries).toHaveLength(1);
  expect(dialogPrimaries[0]).toBe(within(dialog).getByRole("button", { name: "Start" }));

  cleanup();
  const { container } = render(<ProfileForm profile={saved} onSave={vi.fn()} />);
  const formPrimaries = primaries(container);
  expect(formPrimaries).toHaveLength(1);
  expect(formPrimaries[0]).toBe(screen.getByRole("button", { name: /save/i }));
});
