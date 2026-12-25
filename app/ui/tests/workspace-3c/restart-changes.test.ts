import { expect, test } from "vitest";
import type { LiveSession } from "../../src/api";
import { initialWorkspace, reduce, type WorkspaceState } from "../../src/workspace/store";

const session = (key: string, cwd: string): LiveSession => ({
  key,
  cwd,
  resumeId: "fake-resume",
  agentSessionId: null,
  profileId: null,
  state: "ready",
});

const withChangesOpen = (): WorkspaceState => {
  const old = session("s-1", "/repo/alpha");
  const start = {
    ...initialWorkspace(),
    tabs: [{ id: "chat:s-1", kind: "chat" as const, key: "s-1", title: "s-1", cwd: old.cwd }],
    panes: [{ id: 1, tabs: ["chat:s-1"], active: "chat:s-1", error: null }],
    focus: 1,
    live: [old],
    chatSessions: { "s-1": old },
    nextPane: 2,
  } as unknown as WorkspaceState;
  return reduce(start, { type: "openChanges", key: "s-1", cwd: "/repo/alpha" });
};

test("restart_moves_the_changes_tab_to_the_new_session", () => {
  const opened = withChangesOpen();
  expect(opened.panes[0].tabs).toEqual(["chat:s-1", "changes:s-1"]);

  const restarted = reduce(opened, {
    type: "replaceChat",
    oldKey: "s-1",
    session: session("s-2", "/repo/alpha"),
  });

  expect(restarted.tabs.some((t) => t.id === "changes:s-1")).toBe(false);
  const moved = restarted.tabs.find((t) => t.id === "changes:s-2");
  expect(moved).toMatchObject({ kind: "changes", key: "s-2", cwd: "/repo/alpha" });
  expect(restarted.panes[0].tabs).toEqual(["chat:s-2", "changes:s-2"]);
  expect(restarted.panes[0].active).toBe("changes:s-2");

  const again = reduce(restarted, { type: "openChanges", key: "s-2", cwd: "/repo/alpha" });
  expect(again.tabs.filter((t) => t.kind === "changes")).toHaveLength(1);
});
