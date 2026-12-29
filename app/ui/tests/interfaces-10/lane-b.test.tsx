import { expect, test } from "vitest";
import { read } from "./source";

test("changes_slot_wire_and_no_source_control_yet", async () => {
  const workspace = read("app/ui/src/workspace/Workspace.tsx");
  expect(workspace, "the Changes slot gets its terminal opener").toContain("onOpenTerminal");
  const scm = await import("../../src/changes/scmApi");
  expect(typeof scm.gitStage).toBe("function");
  const changes = read("app/ui/src/changes/ChangesView.tsx");
  expect(changes, "the source control part is lane B's").not.toContain("SourceControl");
});
