import { afterEach, expect, test } from "vitest";
import type { Attachment } from "../../src/agent-types";
import { clearQueue, enqueue, queueOf } from "../../src/chat/queue";
import { createChatStore } from "../../src/chat/sessionStore";

const shot: Attachment = {
  id: "fake-attachment-1",
  kind: "image",
  name: "fake-shot.png",
  path: null,
  mediaType: "image/png",
  bytes: 10,
  width: 1,
  height: 1,
  previewDataUrl: null,
};

afterEach(() => {
  clearQueue("old");
  clearQueue("new");
});

test("restart_drops_queued_attachments_and_says_so", () => {
  const store = createChatStore();
  enqueue("old", { text: "look at this", attachments: [shot] });
  enqueue("old", { text: "", attachments: [shot] });
  enqueue("old", { text: "plain", attachments: [] });
  store.carry("old", "new", "Session restarted");

  const moved = queueOf("new").items.map((q) => q.message);
  expect(moved).toEqual([
    { text: "look at this", attachments: [] },
    { text: "plain", attachments: [] },
  ]);
  expect(JSON.stringify(queueOf("new"))).not.toContain("fake-attachment-1");
  const notes = store
    .get("new")
    .items.flatMap((i) => (i.kind === "notice" ? [i.text] : []))
    .join(" ");
  expect(notes).toMatch(/attachments were dropped/i);
});

test("restart_without_queued_attachments_keeps_the_plain_notice", () => {
  const store = createChatStore();
  enqueue("old", { text: "plain", attachments: [] });
  store.carry("old", "new", "Session restarted");
  const notes = store.get("new").items.flatMap((i) => (i.kind === "notice" ? [i.text] : []));
  expect(notes).toEqual(["Session restarted"]);
});
