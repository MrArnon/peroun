import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { RemoveConfirm } from "../../../src/extensions/mcp/RemoveConfirm";

afterEach(cleanup);

test("the remove confirmation puts Cancel first and focuses it", () => {
  render(<RemoveConfirm name="tracker" onRemove={vi.fn()} onCancel={vi.fn()} />);
  const dialog = screen.getByRole("alertdialog", { name: "Remove tracker?" });
  const buttons = within(dialog).getAllByRole("button");
  expect(buttons.map((b) => b.textContent)).toEqual(["Cancel", "Remove"]);
  expect(buttons[0]).toHaveFocus();
});
