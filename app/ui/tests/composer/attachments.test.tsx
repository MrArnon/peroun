import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Attachment } from "../../src/agent-types";
import * as api from "../../src/api";
import {
  clearPendingAttachments,
  pendingAttachments,
  setPendingAttachments,
} from "../../src/chat/attachments/pending";
import { formatBytes, readAsBase64 } from "../../src/chat/attachments/readImage";
import { Composer } from "../../src/chat/Composer";
import type { OutgoingMessage } from "../../src/chat/outgoing";

vi.mock("../../src/api");
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async () => () => {} }),
}));

type Props = ComponentProps<typeof Composer>;

const alpha: Attachment = {
  id: "att-fake-alpha",
  kind: "image",
  name: "alpha.png",
  path: null,
  mediaType: "image/png",
  bytes: 849_920,
  width: 4,
  height: 5,
  previewDataUrl: "data:image/png;base64,RkFLRS1QUkVWSUVX",
};

const docs: Attachment = {
  id: "att-fake-docs",
  kind: "folder",
  name: "fake-docs",
  path: "/fake/work/fake-docs",
  mediaType: null,
  bytes: 0,
  width: null,
  height: null,
  previewDataUrl: null,
};

const fileAtt = (n: number): Attachment => ({
  id: `att-fake-${n}`,
  kind: "file",
  name: `fake-${n}.txt`,
  path: `/fake/work/fake-${n}.txt`,
  mediaType: null,
  bytes: 10 + n,
  width: null,
  height: null,
  previewDataUrl: null,
});

function mount(extra: { key?: string; disabled?: boolean } = {}) {
  const onSend = vi.fn<(m: OutgoingMessage) => boolean | undefined>(() => undefined);
  const props = (over: { disabled?: boolean }) =>
    ({
      sessionKey: extra.key ?? "s-1",
      cwd: "/fake/work",
      running: false,
      disabled: over.disabled ?? false,
      onSend,
      onInterrupt: vi.fn(),
    }) as unknown as Props;
  const view = render(<Composer {...props({ disabled: extra.disabled })} />);
  const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
  const rerender = (over: { disabled?: boolean }) => view.rerender(<Composer {...props(over)} />);
  return { ...view, box, onSend, rerender };
}

const chipList = () => screen.queryByRole("list", { name: "Attachments" });
const chipCount = () => {
  const list = chipList();
  return list ? within(list).queryAllByRole("listitem").length : 0;
};

async function pick(list: Attachment[]) {
  vi.mocked(api.attachmentPick).mockResolvedValueOnce(list);
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Attach files" }));
  });
}

function statusWith(text: string) {
  return screen.queryAllByRole("status").find((el) => el.textContent?.includes(text)) ?? null;
}

function pasteImage(box: HTMLElement, file: File) {
  return fireEvent.paste(box, {
    clipboardData: {
      files: [file],
      items: [],
      types: ["Files", "text/plain"],
      getData: (t: string) => (t === "text/plain" ? "fake pasted words" : ""),
    },
  });
}

const bytesBase64 = (bytes: Uint8Array) => btoa(String.fromCharCode(...bytes));

beforeEach(() => {
  for (const key of ["s-1", "s-2"]) clearPendingAttachments(key);
  vi.mocked(api.attachmentPick).mockReset().mockResolvedValue([]);
  vi.mocked(api.attachmentAddImage).mockReset().mockResolvedValue(alpha);
  vi.mocked(api.attachmentAddPaths).mockReset().mockResolvedValue([]);
  vi.mocked(api.attachmentRemove).mockReset().mockResolvedValue(undefined);
});

afterEach(cleanup);

test("attach_button_adds_picked_files", async () => {
  mount();
  const attach = screen.getByRole("button", { name: "Attach files" });
  expect(attach).toHaveAttribute("title", "Attach files");
  await pick([alpha, docs]);
  expect(api.attachmentPick).toHaveBeenCalledTimes(1);
  expect(api.attachmentPick).toHaveBeenCalledWith("s-1");
  await waitFor(() => expect(chipCount()).toBe(2));
  const list = chipList() as HTMLElement;
  expect(within(list).getByRole("button", { name: "Preview alpha.png" })).toBeInTheDocument();
  expect(within(list).getByText("fake-docs")).toBeInTheDocument();
});

test("paste_of_an_image_attaches_it", async () => {
  const { box } = mount();
  fireEvent.change(box(), { target: { value: "draft words" } });
  const bytes = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x66, 0x61, 0x6b]);
  const file = new File([bytes], "alpha.png", { type: "image/png" });

  let notPrevented = true;
  await act(async () => {
    notPrevented = pasteImage(box(), file);
  });
  expect(notPrevented).toBe(false);

  await waitFor(() =>
    expect(api.attachmentAddImage).toHaveBeenCalledWith(
      "s-1",
      "image/png",
      bytesBase64(bytes),
      "alpha.png",
    ),
  );
  expect(api.attachmentAddImage).toHaveBeenCalledTimes(1);
  const data = vi.mocked(api.attachmentAddImage).mock.calls[0][2];
  expect(data.startsWith("data:")).toBe(false);
  expect(box().value).toBe("draft words");
  await waitFor(() => expect(chipCount()).toBe(1));
});

test("paste_of_text_stays_text", async () => {
  const { box } = mount();
  let notPrevented = false;
  await act(async () => {
    notPrevented = fireEvent.paste(box(), {
      clipboardData: {
        files: [],
        items: [],
        types: ["text/plain"],
        getData: (t: string) => (t === "text/plain" ? "fake pasted words" : ""),
      },
    });
  });
  expect(notPrevented).toBe(true);
  expect(api.attachmentAddImage).not.toHaveBeenCalled();
  expect(chipCount()).toBe(0);
});

test("chips_show_names_thumbnails_and_remove", async () => {
  mount();
  await pick([alpha, docs]);
  await waitFor(() => expect(chipCount()).toBe(2));
  const list = chipList() as HTMLElement;

  const previewButton = within(list).getByRole("button", { name: "Preview alpha.png" });
  const imageChip = previewButton.closest("li, [role='listitem']") as HTMLElement;
  expect(imageChip).not.toBeNull();
  const thumb = imageChip.querySelector("img");
  expect(thumb).not.toBeNull();
  expect(thumb).toHaveAttribute("src", alpha.previewDataUrl);
  expect(thumb).toHaveAttribute("alt", "");
  expect(imageChip.textContent).toContain("830 KB");

  const folderName = within(list).getByText("fake-docs");
  const folderChip = folderName.closest("li, [role='listitem']") as HTMLElement;
  expect(folderChip).not.toBeNull();
  expect(folderChip).not.toBe(imageChip);
  expect(within(folderChip).getByRole("button", { name: "Remove fake-docs" })).toBeInTheDocument();

  fireEvent.click(within(list).getByRole("button", { name: "Remove alpha.png" }));
  expect(api.attachmentRemove).toHaveBeenCalledWith("s-1", "att-fake-alpha");
  expect(screen.queryByRole("button", { name: "Preview alpha.png" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Remove alpha.png" })).not.toBeInTheDocument();
  expect(chipCount()).toBe(1);
  await act(async () => {});
});

test("refusals_are_announced", async () => {
  const { box } = mount();
  expect(screen.queryAllByRole("status").some((el) => el.textContent === "")).toBe(true);
  const file = new File([new Uint8Array([1, 2, 3])], "alpha.png", { type: "image/png" });

  vi.mocked(api.attachmentAddImage).mockRejectedValueOnce("Images up to 5 MB.");
  await act(async () => {
    pasteImage(box(), file);
  });
  await waitFor(() => expect(statusWith("Images up to 5 MB.")).not.toBeNull());
  expect(statusWith("Images up to 5 MB.")).toHaveAttribute("role", "status");
  expect(chipCount()).toBe(0);

  vi.mocked(api.attachmentAddImage).mockRejectedValueOnce(new Error("boom /secret/path"));
  await act(async () => {
    pasteImage(box(), file);
  });
  await waitFor(() => expect(statusWith("Could not attach that.")).not.toBeNull());
  expect(screen.queryByText(/secret/)).not.toBeInTheDocument();
  expect(statusWith("Images up to 5 MB.")).toBeNull();

  vi.mocked(api.attachmentAddImage).mockResolvedValueOnce(alpha);
  await act(async () => {
    pasteImage(box(), file);
  });
  await waitFor(() => expect(chipCount()).toBe(1));
  await waitFor(() => expect(statusWith("Could not attach that.")).toBeNull());
  expect(screen.queryAllByRole("status").some((el) => el.textContent === "")).toBe(true);
});

test("ten_attachments_a_message", async () => {
  const nine = Array.from({ length: 9 }, (_, i) => fileAtt(i + 1));
  setPendingAttachments("s-1", nine);
  mount();
  expect(chipCount()).toBe(9);

  await pick([fileAtt(10), fileAtt(11), fileAtt(12)]);
  await waitFor(() => expect(chipCount()).toBe(10));
  const list = chipList() as HTMLElement;
  expect(within(list).getByText("fake-10.txt")).toBeInTheDocument();
  expect(within(list).queryByText("fake-11.txt")).not.toBeInTheDocument();
  expect(within(list).queryByText("fake-12.txt")).not.toBeInTheDocument();

  await waitFor(() => expect(api.attachmentRemove).toHaveBeenCalledTimes(2));
  expect(api.attachmentRemove).toHaveBeenCalledWith("s-1", "att-fake-11");
  expect(api.attachmentRemove).toHaveBeenCalledWith("s-1", "att-fake-12");
  await waitFor(() => expect(statusWith("Up to 10 attachments a message.")).not.toBeNull());
  expect(pendingAttachments("s-1")).toHaveLength(10);
});

test("send_carries_attachments_and_clears", async () => {
  const { onSend } = mount();
  await pick([alpha, docs]);
  await waitFor(() => expect(chipCount()).toBe(2));

  const send = screen.getByRole("button", { name: "Send" });
  expect(send).toBeEnabled();
  await act(async () => {
    fireEvent.click(send);
  });
  expect(onSend).toHaveBeenCalledTimes(1);
  expect(onSend).toHaveBeenCalledWith({ text: "", attachments: [alpha, docs] });
  expect(chipCount()).toBe(0);
  expect(pendingAttachments("s-1")).toEqual([]);
});

test("chips_survive_a_remount", async () => {
  const first = mount();
  await pick([alpha, docs]);
  await waitFor(() => expect(chipCount()).toBe(2));
  first.unmount();

  mount();
  expect(chipCount()).toBe(2);
  expect(screen.getByRole("button", { name: "Preview alpha.png" })).toBeInTheDocument();
  cleanup();

  mount({ key: "s-2" });
  expect(chipCount()).toBe(0);
});

test("closed_session_clears_chips", async () => {
  const view = mount();
  await pick([alpha, docs]);
  await waitFor(() => expect(chipCount()).toBe(2));

  await act(async () => {
    view.rerender({ disabled: true });
  });
  expect(chipCount()).toBe(0);
  expect(pendingAttachments("s-1")).toEqual([]);
});

test("names_are_inert", async () => {
  const { container } = mount();
  await pick([{ ...fileAtt(1), id: "att-fake-markup", name: "<b>x</b>" }]);
  await waitFor(() => expect(chipCount()).toBe(1));
  expect(screen.getByText("<b>x</b>")).toBeInTheDocument();
  expect(container.querySelector("b")).toBeNull();
});

test("helpers", async () => {
  expect(formatBytes(12)).toBe("12 B");
  expect(formatBytes(849_920)).toBe("830 KB");
  expect(formatBytes(2_516_582)).toBe("2.4 MB");
  const blob = new Blob([new Uint8Array([0x66, 0x61, 0x6b])]);
  expect(await readAsBase64(blob)).toBe("ZmFr");
});
