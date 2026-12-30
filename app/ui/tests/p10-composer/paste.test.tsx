import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Attachment } from "../../src/agent-types";
import * as api from "../../src/api";
import { clearPendingAttachments } from "../../src/chat/attachments/pending";
import { Composer } from "../../src/chat/Composer";
import type { OutgoingMessage } from "../../src/chat/outgoing";

vi.mock("../../src/api");
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async () => () => {} }),
}));

type Props = ComponentProps<typeof Composer>;

const image = (name: string): Attachment => ({
  id: `att-fake-${name}`,
  kind: "image",
  name,
  path: null,
  mediaType: "image/png",
  bytes: 11,
  width: 4,
  height: 5,
  previewDataUrl: "data:image/png;base64,RkFLRS1QUkVWSUVX",
});

const PNG = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x66, 0x61, 0x6b]);
const pngFile = (name: string) => new File([PNG], name, { type: "image/png" });

function mount() {
  const props = {
    sessionKey: "s-1",
    cwd: "/fake/work",
    running: false,
    disabled: false,
    onSend: vi.fn<(m: OutgoingMessage) => boolean | undefined>(() => undefined),
    onInterrupt: vi.fn(),
  } as unknown as Props;
  render(<Composer {...props} />);
}

const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
const chipCount = () => {
  const list = screen.queryByRole("list", { name: "Attachments" });
  return list ? within(list).queryAllByRole("listitem").length : 0;
};

const valueSetter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")
  ?.set as (this: HTMLTextAreaElement, v: string) => void;

// The browser's typed insert at the caret: replaces the selection and fires an input event.
const execCommand = vi.fn((command: string, _ui?: boolean, text?: string) => {
  const el = document.activeElement;
  if (command !== "insertText" || !(el instanceof HTMLTextAreaElement)) return false;
  const start = el.selectionStart ?? el.value.length;
  const end = el.selectionEnd ?? start;
  const next = el.value.slice(0, start) + (text ?? "") + el.value.slice(end);
  valueSetter.call(el, next);
  const caret = start + (text ?? "").length;
  el.setSelectionRange(caret, caret);
  el.dispatchEvent(new Event("input", { bubbles: true }));
  return true;
});

const doc = document as unknown as { execCommand?: unknown };
const inserts = () => execCommand.mock.calls.filter((c) => c[0] === "insertText");

function paste(files: File[], text: string): boolean {
  return fireEvent.paste(box(), {
    clipboardData: {
      files,
      items: [],
      types: ["Files", "text/plain"],
      getData: (t: string) => (t === "text/plain" ? text : ""),
    },
  });
}

const draftWithCaret = (value: string, caret: number) => {
  fireEvent.change(box(), { target: { value } });
  box().focus();
  box().setSelectionRange(caret, caret);
};

beforeEach(() => {
  clearPendingAttachments("s-1");
  execCommand.mockClear();
  doc.execCommand = execCommand;
  vi.mocked(api.attachmentAddImage).mockReset();
  vi.mocked(api.attachmentAddPaths).mockReset().mockResolvedValue([]);
  vi.mocked(api.attachmentRemove).mockReset().mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  delete doc.execCommand;
});

test("paste_keeps_text_and_image", async () => {
  vi.mocked(api.attachmentAddImage).mockResolvedValue(image("alpha.png"));
  mount();
  draftWithCaret("draft words", 6);

  let notPrevented = true;
  await act(async () => {
    notPrevented = paste([pngFile("alpha.png")], "fake pasted ");
  });
  expect(notPrevented, "the handler takes the paste").toBe(false);
  await waitFor(() => expect(inserts()).toEqual([["insertText", false, "fake pasted "]]));
  expect(box().value).toBe("draft fake pasted words");

  await waitFor(() => expect(api.attachmentAddImage).toHaveBeenCalledTimes(1));
  expect(vi.mocked(api.attachmentAddImage).mock.calls[0][3]).toBe("alpha.png");
  await waitFor(() => expect(chipCount()).toBe(1));
  expect(box().value).toBe("draft fake pasted words");
});

test("paste_of_names_only_attaches", async () => {
  vi.mocked(api.attachmentAddImage)
    .mockResolvedValueOnce(image("alpha.png"))
    .mockResolvedValueOnce(image("beta.png"))
    .mockResolvedValueOnce(image("gamma.png"));
  mount();
  draftWithCaret("draft words", 6);

  let notPrevented = true;
  await act(async () => {
    notPrevented = paste([pngFile("alpha.png"), pngFile("beta.png")], "alpha.png\r\nbeta.png\n");
  });
  expect(notPrevented).toBe(false);
  await waitFor(() => expect(api.attachmentAddImage).toHaveBeenCalledTimes(2));
  expect(inserts(), "the names are not inserted").toEqual([]);
  expect(box().value).toBe("draft words");
  await waitFor(() => expect(chipCount()).toBe(2));

  await act(async () => {
    paste([pngFile("gamma.png")], "  gamma.png  ");
  });
  await waitFor(() => expect(api.attachmentAddImage).toHaveBeenCalledTimes(3));
  expect(inserts()).toEqual([]);
  expect(box().value).toBe("draft words");
  await waitFor(() => expect(chipCount()).toBe(3));
});
