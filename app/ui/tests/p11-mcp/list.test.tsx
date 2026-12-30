import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as recheck from "../../src/workspace/mcpRecheck";
import * as watch from "../../src/workspace/mcpWatch";
import { ext, freshFolder } from "../extensions/mcp/mocks";
import { renderPanel } from "../extensions/mcp/render";
import { row } from "../p10-mcp/harness";
import {
  endPanelTest,
  openSessions,
  PROBLEMS,
  problemRow,
  reconnectConnects,
  resetPanelApis,
} from "./panel";
import { NAME, NOT_CHECKED_YET, OTHER, PRESS_CHECK_NOW, switchOf } from "./support";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/mcp/mocks")).createExtApiMock(),
);

beforeEach(() => resetPanelApis(true));

afterEach(() => {
  endPanelTest();
  cleanup();
});

test("not_checked_yet_hides_under_problems", async () => {
  const alpha = freshFolder("alpha");
  renderPanel({ folder: alpha });
  await waitFor(() => expect(screen.getByText(NOT_CHECKED_YET)).toBeInTheDocument());

  openSessions([["l1", alpha, [[NAME, "needs-auth"]]]]);
  await problemRow(NAME);
  await waitFor(() => expect(screen.queryByText(NOT_CHECKED_YET)).toBeNull());

  // A failed problem hides it as well.
  openSessions([
    ["l1", alpha, [[NAME, "needs-auth"]]],
    ["l2", alpha, [[OTHER, "failed"]]],
  ]);
  act(() => watch.setFromStatus("l1", alpha, [row(NAME, "connected")]));
  await problemRow(OTHER);
  expect(screen.queryByText(NOT_CHECKED_YET)).toBeNull();

  // Once no problem remains, the line shows again.
  act(() => watch.setFromStatus("l2", alpha, [row(OTHER, "connected")]));
  await waitFor(() => expect(screen.queryByText(PROBLEMS)).toBeNull());
  await waitFor(() => expect(screen.getByText(NOT_CHECKED_YET)).toBeInTheDocument());
});

test("the_list_says_press_check_now", async () => {
  switchOf(recheck).setAutoAuthReconnect(false);
  const alpha = freshFolder("alpha");
  openSessions([["l3", alpha, [[NAME, "needs-auth"]]]]);
  const first = renderPanel({ folder: alpha });
  await problemRow(NAME);
  await waitFor(() => expect(screen.getByText(PRESS_CHECK_NOW)).toBeInTheDocument());
  first.unmount();

  // With automatic reconnects on, the list says nothing of it.
  switchOf(recheck).setAutoAuthReconnect(true);
  renderPanel({ folder: alpha });
  await problemRow(NAME);
  expect(screen.queryByText(PRESS_CHECK_NOW)).toBeNull();
});

test("the_rows_clear_after_a_sign_in_elsewhere", async () => {
  switchOf(recheck).setAutoAuthReconnect(false);
  const alpha = freshFolder("alpha");
  const beta = freshFolder("beta");
  openSessions([
    ["l4", alpha, [[NAME, "needs-auth"]]],
    ["l5", beta, [[NAME, "needs-auth"]]],
  ]);
  // Signed in elsewhere: a session reads it only once it reconnects the server.
  reconnectConnects();
  renderPanel({ folder: alpha });
  await problemRow(NAME);
  expect(ext.agentMcpReconnect).not.toHaveBeenCalled();

  fireEvent.click(screen.getAllByRole("button", { name: "Check now" })[0]);
  await waitFor(() => {
    expect(ext.agentMcpReconnect).toHaveBeenCalledWith("l4", NAME);
    expect(ext.agentMcpReconnect).toHaveBeenCalledWith("l5", NAME);
  });
  await waitFor(() => expect(watch.problems()).toEqual([]));
  await waitFor(() => expect(screen.queryByText(PROBLEMS)).toBeNull());
});
