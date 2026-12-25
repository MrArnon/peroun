import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { McpPanel } from "../../../src/extensions/mcp/McpPanel";
import { Announce } from "../../../src/extensions/parts/announce";
import type { Jobs } from "../../../src/extensions/parts/jobs";
import { resetApi } from "../../workspace/helpers";
import { freshFolder, jobResults, listResult, makeJobs, resetExtApi, server } from "./mocks";
import { waitForRow } from "./render";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./mocks")).createExtApiMock());

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  resetApi();
  resetExtApi();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const live = (el: Element) => el.closest("[role='status'], [role='alert'], [aria-live]");

test("the check time is plain text and only a finished check is spoken", async () => {
  const announce = vi.fn(() => () => {});
  const { run, toast } = makeJobs();
  jobResults.set("job-list", listResult([server("srv-time", "connected")]));
  render(
    <Announce.Provider value={announce}>
      <McpPanel
        folder={freshFolder()}
        jobs={{ run, toast } as unknown as Jobs}
        visible
        onOpenTerminal={vi.fn()}
        onLiveStatus={vi.fn()}
      />
    </Announce.Provider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Check now" }));
  await waitForRow("srv-time");
  const checked = await screen.findByText("Checked just now");
  expect(live(checked)).toBeNull();
  await waitFor(() => expect(announce).toHaveBeenCalledWith("Checked just now"));
  expect(announce).toHaveBeenCalledTimes(1);

  await act(async () => {
    await vi.advanceTimersByTimeAsync(150_000);
  });
  const later = screen.getByText("Checked 2 min ago");
  expect(live(later)).toBeNull();
  expect(announce).toHaveBeenCalledTimes(1);
});
