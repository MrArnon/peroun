import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { listedRow, QUIT_LINE, record } from "../p13-interrupted/helpers";
import { flush, P, R } from "../p14-sign-in/harness";
import { mocks } from "../workspace/helpers";
import { renderApp, setUp } from "./world";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../p14-connections/fixtures")).apiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p14-sign-in/harness")).accountApiMock(),
);
vi.mock("../../src/agents/agentsApi", async () =>
  (await import("../p14-sign-in/harness")).agentsApiMock(),
);

await import("../../src/api");
await import("../../src/profiles/accountApi");

vi.setConfig({ testTimeout: 20_000 });

const SID = "fake-sid-conn-1";
const REFUSED = "This connection is for another agent";

afterEach(async () => {
  await flush();
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const lineRegion = () =>
  screen.getByText(QUIT_LINE).closest('[role="status"]') as HTMLElement | null;

test("a_refused_resume_on_a_connection_keeps_the_line", async () => {
  localStorage.clear();
  setUp({ profiles: [P.inherit, P.sub, P.one, P.two], rows: [R.codex, R.copilot, R.gemini] });
  const row = listedRow(SID, {
    id: `acp:codex-acp:${SID}`,
    title: "Fake work on a folder",
    agent: "codex-acp",
    cwd: "/work/alpha",
    connection: P.one.id,
  });
  mocks.listSessions.mockResolvedValue([row]);
  mocks.interruptedList = vi.fn().mockResolvedValue([
    record({
      agentId: "codex-acp",
      agentSessionId: SID,
      folder: "/work/alpha",
      profileId: P.one.id,
    }),
  ]);
  mocks.agentStart = vi.fn().mockRejectedValue(new Error(REFUSED));
  await renderApp();

  fireEvent.click(await screen.findByRole("option", { name: /Fake work on a folder/ }));
  await screen.findByText(QUIT_LINE);
  const resume = await waitFor(() => {
    const found = screen
      .getAllByRole("button", { name: "Resume" })
      .find((b) => lineRegion()?.contains(b) ?? false);
    if (!found) throw new Error("no Resume on the line yet");
    return found;
  });
  await act(async () => {
    fireEvent.click(resume);
  });
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  expect(mocks.agentStart.mock.calls[0][0]).toMatchObject({
    agentId: "codex-acp",
    resumeId: SID,
    profileId: P.one.id,
  });
  await screen.findByText(REFUSED);
  await flush();
  expect(screen.getByText(QUIT_LINE)).toBeInTheDocument();
  expect(mocks.interruptedDismiss).not.toHaveBeenCalled();
  const line = lineRegion() as HTMLElement;
  expect(line).not.toBeNull();
  expect(
    within(line).getByText(QUIT_LINE).compareDocumentPosition(screen.getByText(REFUSED)) &
      Node.DOCUMENT_POSITION_FOLLOWING,
    "the error sits under the line",
  ).toBeTruthy();
  await waitFor(() => expect(within(line).getByRole("button", { name: "Resume" })).toBeEnabled());
  expect(within(line).getByRole("button", { name: "Dismiss" })).toBeEnabled();
});
