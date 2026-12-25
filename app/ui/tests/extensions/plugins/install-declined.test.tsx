import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { PluginsPanel } from "../../../src/extensions/plugins/PluginsPanel";
import { resetApi } from "../../workspace/helpers";
import {
  available,
  ext,
  type FakeJobs,
  fail,
  fakeJobs,
  handlers,
  list,
  ok,
  resetExtApi,
  toasted,
} from "./helpers";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());

let jobs: FakeJobs;

beforeEach(() => {
  resetApi();
  resetExtApi();
  jobs = fakeJobs();
});

afterEach(cleanup);

const NEEDS_TERMINAL = "Install it in a terminal to review that command first.";

const offerTerminal = async (onOpenTerminal = vi.fn()) => {
  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    ok(list([], withAvailable ? [available("formatter")] : []));
  handlers.extPluginAction = () => fail("needsTerminal", NEEDS_TERMINAL);
  const props: PanelProps = {
    folder: null,
    jobs: jobs as unknown as PanelProps["jobs"],
    visible: true,
    onOpenTerminal,
  };
  render(<PluginsPanel {...props} />);
  fireEvent.click(await screen.findByRole("button", { name: "Show available plugins" }));
  fireEvent.click(await screen.findByRole("button", { name: "Install formatter" }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "For you, everywhere" }));
  return screen.findByRole("button", { name: "Install in a terminal" });
};

test("a declined install terminal is a cancel and keeps focus on its button", async () => {
  const onOpenTerminal = vi.fn();
  let refuse: (e: unknown) => void = () => {};
  const asked = new Promise<string>((_resolve, reject) => {
    refuse = reject;
  });
  const button = await offerTerminal(onOpenTerminal);
  ext.extInstallInTerminal.mockReturnValue(asked);
  button.focus();
  fireEvent.click(button);
  await waitFor(() => expect(button).toHaveAttribute("aria-busy", "true"));
  fireEvent.click(button);
  expect(ext.extInstallInTerminal).toHaveBeenCalledTimes(1);

  refuse({ code: "declined", message: "Declined" });
  await waitFor(() => expect(toasted(jobs, "Cancelled", "info")).toBe(true));
  expect(jobs.toast.mock.calls.some(([, tone]) => tone === "error")).toBe(false);
  expect(onOpenTerminal).not.toHaveBeenCalled();
  const again = screen.getByRole("button", { name: "Install in a terminal" });
  expect(again).toBe(button);
  expect(again).toHaveFocus();
  expect(again).not.toHaveAttribute("aria-busy");
});

test("another failure still closes the notice with an error", async () => {
  const button = await offerTerminal();
  ext.extInstallInTerminal.mockRejectedValue({ code: "failed", message: "No terminal" });
  fireEvent.click(button);
  await waitFor(() => expect(toasted(jobs, "No terminal", "error")).toBe(true));
  expect(screen.queryByRole("button", { name: "Install in a terminal" })).toBeNull();
});
