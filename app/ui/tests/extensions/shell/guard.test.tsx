import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { ExtensionsSlot } from "../../../src/workspace/ExtensionsSlot";

const h = vi.hoisted(() => ({ broken: true }));

vi.mock("../../../src/extensions/ExtensionsView", async () => {
  const { createElement } = await import("react");
  function View() {
    if (h.broken) throw new Error("unexpected shape");
    return createElement("p", null, "Manager view");
  }
  return { default: View };
});

afterEach(cleanup);

test("a render error in the manager shows a retry instead of unmounting the app", async () => {
  const quiet = vi.spyOn(console, "error").mockImplementation(() => {});
  render(
    <div>
      <p>Chat stays</p>
      <ExtensionsSlot onOpenTerminal={vi.fn()} onLiveStatus={vi.fn()} />
    </div>,
  );
  expect(await screen.findByRole("alert")).toHaveTextContent("Plugins and MCP could not load.");
  expect(screen.getByText("Chat stays")).toBeInTheDocument();

  h.broken = false;
  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(await screen.findByText("Manager view")).toBeInTheDocument();
  expect(screen.queryByRole("alert")).toBeNull();
  quiet.mockRestore();
});
