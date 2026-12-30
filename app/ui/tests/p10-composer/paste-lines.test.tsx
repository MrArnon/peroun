import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { clearPendingAttachments } from "../../src/chat/attachments/pending";
import { Composer } from "../../src/chat/Composer";

vi.mock("../../src/api");
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async () => () => {} }),
}));

const execCommand = vi.fn(() => true);
const doc = document as unknown as { execCommand?: unknown };
const inserted = () => execCommand.mock.calls.map((c) => (c as unknown[])[2]);

const png = (name: string) => new File([new Uint8Array([0x89, 0x50])], name, { type: "image/png" });

function mount() {
  const props = {
    sessionKey: "s-lines",
    cwd: "/fake/work",
    running: false,
    disabled: false,
    onSend: vi.fn(),
    onInterrupt: vi.fn(),
  } as unknown as ComponentProps<typeof Composer>;
  render(<Composer {...props} />);
}

function pasteInto(files: File[], text: string) {
  const box = screen.getByRole("textbox", { name: "Message" });
  box.focus();
  fireEvent.paste(box, {
    clipboardData: {
      files,
      items: [],
      types: ["Files", "text/plain"],
      getData: (t: string) => (t === "text/plain" ? text : ""),
    },
  });
}

beforeEach(() => {
  clearPendingAttachments("s-lines");
  execCommand.mockClear();
  doc.execCommand = execCommand;
  vi.mocked(api.attachmentAddImage)
    .mockReset()
    .mockImplementation(async (_key, _bytes, _type, name) => ({
      id: `att-fake-${name}`,
      kind: "image",
      name,
      path: null,
      mediaType: "image/png",
      bytes: 2,
      width: 1,
      height: 1,
      previewDataUrl: "data:image/png;base64,RkFLRQ==",
    }));
  vi.mocked(api.attachmentAddPaths).mockReset().mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
  delete doc.execCommand;
});

test("names_split_on_a_lone_carriage_return", async () => {
  mount();
  await act(async () => pasteInto([png("one.png"), png("two.png")], "one.png\rtwo.png"));
  await waitFor(() => expect(api.attachmentAddImage).toHaveBeenCalledTimes(2));
  expect(inserted()).toEqual([]);
});

test("a_comma_in_a_name_is_not_a_line_break", async () => {
  mount();
  await act(async () => pasteInto([png("one,two.png")], "one\ntwo.png"));
  await waitFor(() => expect(inserted()).toEqual(["one\ntwo.png"]));
});
