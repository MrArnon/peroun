import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { MarketplacesPanel } from "../../../src/extensions/marketplaces/MarketplacesPanel";
import { resetApi } from "../../workspace/helpers";
import { deferred, ext, type FakeJobs, fail, fakeJobs, handlers, resetExtApi } from "./helpers";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());

let jobs: FakeJobs;

beforeEach(() => {
  resetApi();
  resetExtApi();
  jobs = fakeJobs();
});

afterEach(cleanup);

const props = (): PanelProps => ({
  folder: null,
  jobs: jobs as unknown as PanelProps["jobs"],
  visible: true,
  onOpenTerminal: vi.fn(),
});

test("add_keeps_focus_and_sends_once_while_running", async () => {
  const gate = deferred<void>();
  const base = jobs.run.getMockImplementation();
  jobs.run.mockImplementation(async (start) => {
    const o = await base?.(start);
    if (ext.extMarketplaceAction.mock.calls.length > 0) await gate.promise;
    return o as never;
  });
  render(<MarketplacesPanel {...props()} />);

  fireEvent.change(screen.getByRole("textbox", { name: "Source" }), {
    target: { value: "example/tools" },
  });
  const add = screen.getByRole("button", { name: "Add" });
  act(() => add.focus());
  fireEvent.click(add);
  await waitFor(() => expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(1));
  expect(add).not.toBeDisabled();
  expect(add).toHaveAttribute("aria-disabled", "true");
  expect(add).toHaveAttribute("aria-busy", "true");
  expect(document.activeElement).toBe(add);
  fireEvent.click(add);
  await act(async () => {});
  expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(1);

  await act(async () => gate.resolve());
  await waitFor(() => expect(add).not.toHaveAttribute("aria-disabled"));
});

test("a_later_failure_clears_the_field_error", async () => {
  handlers.extMarketplaceAction = (req: { source?: string }) =>
    req.source === "-x" ? fail("invalidInput", "not a valid source") : fail("failed", "offline");
  render(<MarketplacesPanel {...props()} />);
  const field = screen.getByRole("textbox", { name: "Source" });

  fireEvent.change(field, { target: { value: "-x" } });
  fireEvent.click(screen.getByRole("button", { name: "Add" }));
  expect(await screen.findByText("not a valid source")).toBeInTheDocument();

  fireEvent.change(field, { target: { value: "example/tools" } });
  fireEvent.click(screen.getByRole("button", { name: "Add" }));
  await waitFor(() => expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(screen.queryByText("not a valid source")).toBeNull());
  expect(field).not.toHaveAttribute("aria-invalid");
  expect(field).toHaveValue("example/tools");
});
