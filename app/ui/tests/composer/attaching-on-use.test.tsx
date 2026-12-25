import { act, cleanup, render } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, expect, test, vi } from "vitest";
import type { Attachment } from "../../src/agent-types";
import { clearPendingAttachments, setPendingAttachments } from "../../src/chat/attachments/pending";
import { Composer } from "../../src/chat/Composer";

const loaded = vi.hoisted(() => vi.fn());

vi.mock("../../src/api");
vi.mock("../../src/chat/attachments/attaching", async (original) => {
  loaded();
  return original();
});

const file: Attachment = {
  id: "att-fake-on-use",
  kind: "file",
  name: "fake-on-use.txt",
  path: "/fake/work/fake-on-use.txt",
  mediaType: null,
  bytes: 1,
  width: null,
  height: null,
  previewDataUrl: null,
};

const props = {
  sessionKey: "s-on-use",
  cwd: "/fake/work",
  running: false,
  onSend: vi.fn(),
  onInterrupt: vi.fn(),
} as unknown as ComponentProps<typeof Composer>;

afterEach(() => {
  cleanup();
  clearPendingAttachments("s-on-use");
});

test("the_attaching_chunk_waits_for_the_first_attachment", async () => {
  render(<Composer {...props} />);
  await act(async () => {
    await new Promise((r) => setTimeout(r, 20));
  });
  expect(loaded).not.toHaveBeenCalled();

  await act(async () => {
    setPendingAttachments("s-on-use", [file]);
    await new Promise((r) => setTimeout(r, 20));
  });
  expect(loaded).toHaveBeenCalled();
});
