import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

beforeEach(() => {
  resetApi();
  localStorage.clear();
  mocks.knownRepos.mockResolvedValue(["/work/alpha"]);
});

afterEach(cleanup);

const openDialog = async () => {
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/alpha" });
  return dialog;
};

test("disabled_start_says_why", async () => {
  const dialog = await openDialog();
  const start = within(dialog).getByRole("button", { name: "Start" });
  expect(start).not.toHaveAttribute("aria-describedby");

  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Use a worktree" }));
  expect(start).toBeDisabled();
  expect(start).toHaveAccessibleDescription("Enter a description to start.");
  expect(within(dialog).getByText("Enter a description to start.")).toBeVisible();

  fireEvent.change(within(dialog).getByRole("textbox", { name: "Description" }), {
    target: { value: "tidy loader" },
  });
  expect(start).toBeEnabled();
  expect(start).not.toHaveAttribute("aria-describedby");
  expect(within(dialog).queryByText("Enter a description to start.")).not.toBeInTheDocument();
});

test("leaving_an_empty_required_field_shows_its_error", async () => {
  const dialog = await openDialog();
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Use a worktree" }));
  const description = within(dialog).getByRole("textbox", { name: "Description" });
  description.focus();
  expect(description).not.toHaveAttribute("aria-invalid");

  fireEvent.blur(description);
  await waitFor(() => expect(description).toHaveAttribute("aria-invalid", "true"));
  expect(description).toHaveAccessibleDescription(/Enter a description for the new branch\./);
  expect(mocks.agentStart).not.toHaveBeenCalled();
});

test("close_session_confirmation_uses_the_danger_variant", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Close alpha" }));
  const confirm = await screen.findByRole("alertdialog", { name: "Close session?" });
  const close = within(confirm).getByRole("button", { name: "Close session" });
  expect(close).toHaveAttribute("data-variant", "danger");
  expect(confirm.querySelectorAll('[data-variant="primary"]')).toHaveLength(0);
  expect(within(confirm).getByRole("button", { name: "Cancel" })).toHaveFocus();
});

test("tab_marker_is_compact_and_keeps_the_title", async () => {
  localStorage.setItem(
    "peroun.workspace.layout",
    JSON.stringify({ panes: [{ tabs: ["chat:k1", "chat:k2"], active: "chat:k1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
  ]);
  render(<App />);
  const tab = await screen.findByRole("tab", { name: /beta/ });
  act(() => {
    listeners.agentEvent?.({
      sessionKey: "k2",
      event: {
        kind: "permissionRequest",
        requestId: "r1",
        toolName: "Bash",
        input: { command: "ls" },
        canAllowAlways: false,
      } as { kind: string },
    });
  });
  await waitFor(() => expect(tab).toHaveAccessibleDescription("Needs you"));

  const marker = tab.querySelector(".attention-marker");
  expect(marker).toHaveClass("attention-compact");
  // The tooltip names the state, or the unseen activity that the marker also stands for.
  expect(marker?.getAttribute("title")).toMatch(/^(Needs you|New activity)$/);
  expect(within(tab).getByText("Needs you")).toHaveClass("visually-hidden");
  expect(within(tab).getByText("beta")).toHaveClass("tab-title");

  const row = within(screen.getByRole("region", { name: "Live sessions" })).getByRole("button", {
    name: /^beta/,
  });
  expect(row.querySelector(".attention-marker")).not.toHaveClass("attention-compact");
  expect(within(row).getByText("Needs you")).not.toHaveClass("visually-hidden");
});

test("empty_live_section_says_so", async () => {
  render(<App />);
  const live = await screen.findByRole("region", { name: "Live sessions" });
  expect(within(live).getByRole("heading", { name: "Live" })).toBeInTheDocument();
  expect(within(live).getByText("No live sessions")).toBeInTheDocument();
});

test("live_hint_goes_once_a_session_is_live", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  render(<App />);
  const region = await screen.findByRole("region", { name: "Live sessions" });
  await within(region).findByRole("button", { name: /^alpha/ });
  expect(within(region).queryByText("No live sessions")).not.toBeInTheDocument();
});
