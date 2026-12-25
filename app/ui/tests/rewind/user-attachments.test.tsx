import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Attachment } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import { Glyph } from "../../src/chat/glyphs";
import type { OutgoingMessage } from "../../src/chat/outgoing";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";
import { createChatStore } from "../../src/chat/sessionStore";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const outgoing: { next: OutgoingMessage | null } = { next: null };

vi.mock("../../src/chat/Composer", async (importOriginal) => {
  const original = await importOriginal<Record<string, unknown>>();
  return {
    ...original,
    Composer: (props: { onSend: (m: OutgoingMessage) => boolean | undefined }) => (
      <button
        type="button"
        onClick={() => {
          if (outgoing.next) props.onSend(outgoing.next);
        }}
      >
        Fake send
      </button>
    ),
  };
});

await import("../../src/api");

type Action = Parameters<typeof reduce>[1];
type Store = ReturnType<typeof createChatStore>;
type StoreEvent = Parameters<Store["dispatch"]>[1];

const PREVIEW = "data:image/png;base64,RkFLRS1QUkVWSUVX";

const promptWithAttachments: Action = {
  kind: "userPrompt",
  text: "see the picture",
  uuid: "uuid-fake-0001",
  images: [{ name: "fake-shot.png", mediaType: "image/png", bytes: 1234, previewDataUrl: PREVIEW }],
  files: [{ kind: "folder", name: "fake-folder" }],
};

type UserItem = Extract<ChatState["items"][number], { kind: "user" }>;

const userItem = (state: ChatState) =>
  state.items.find((item): item is UserItem => item.kind === "user");

beforeEach(() => {
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  outgoing.next = null;
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const mount = (store: Store) =>
  render(<ChatView sessionKey="s-1" title="Chat" cwd="/fake/work" store={store} />);

test("prompt_fields_reach_the_item", () => {
  const state = reduce(initialChatState(), promptWithAttachments);
  expect(userItem(state)).toMatchObject({
    kind: "user",
    text: "see the picture",
    uuid: "uuid-fake-0001",
    images: [
      { name: "fake-shot.png", mediaType: "image/png", bytes: 1234, previewDataUrl: PREVIEW },
    ],
    files: [{ kind: "folder", name: "fake-folder" }],
  });
});

test("attachments_show_under_the_text", () => {
  const store = createChatStore();
  mount(store);
  act(() => {
    store.dispatch("s-1", promptWithAttachments as unknown as StoreEvent, 1);
  });
  expect(screen.getByText("see the picture")).toBeInTheDocument();
  const list = screen.getByRole("list", { name: "Attachments" });
  expect(within(list).getByText("fake-shot.png")).toBeInTheDocument();
  expect(within(list).getByText("fake-folder")).toBeInTheDocument();
  const thumbs = list.querySelectorAll("img");
  expect(thumbs).toHaveLength(1);
  expect(thumbs[0]?.getAttribute("src")).toBe(PREVIEW);
  expect(thumbs[0]?.getAttribute("alt")).toBe("");
});

test("history_items_show_names_only", () => {
  const glyph = render(<Glyph name="image" />);
  const imageGlyph = glyph.container.querySelector("svg")?.innerHTML;
  glyph.unmount();
  expect(imageGlyph).toBeTruthy();

  const store = createChatStore();
  mount(store);
  act(() => {
    store.hydrate("s-1", [
      {
        seq: 1,
        event: {
          kind: "userPrompt",
          text: "from an earlier run",
          uuid: "uuid-fake-0002",
          images: [{ name: "fake-old.png", mediaType: "image/png", bytes: 99 }],
        },
      },
      { seq: 2, event: { kind: "turnEnd", isError: false, durationMs: 1 } },
    ]);
  });
  const list = screen.getByRole("list", { name: "Attachments" });
  expect(within(list).getByText("fake-old.png")).toBeInTheDocument();
  expect(list.querySelector("img")).toBeNull();
  const svgs = Array.from(list.querySelectorAll("svg")).map((svg) => svg.innerHTML);
  expect(svgs).toContain(imageGlyph);
});

test("send_records_what_went", async () => {
  const image: Attachment = {
    id: "att-fake-1",
    kind: "image",
    name: "fake-shot.png",
    path: null,
    mediaType: "image/png",
    bytes: 1234,
    width: 4,
    height: 3,
    previewDataUrl: PREVIEW,
  };
  const file: Attachment = {
    id: "att-fake-2",
    kind: "file",
    name: "fake-notes.txt",
    path: "/fake/work/fake-notes.txt",
    mediaType: null,
    bytes: 42,
    width: null,
    height: null,
    previewDataUrl: null,
  };
  outgoing.next = { text: "look at these", attachments: [image, file] };
  vi.spyOn(crypto, "randomUUID").mockReturnValue("00000000-0000-4000-8000-00000000fake");

  const store = createChatStore();
  mount(store);
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Fake send" }));
  });

  expect(mocks.agentPrompt).toHaveBeenCalledWith("s-1", "look at these", {
    uuid: "00000000-0000-4000-8000-00000000fake",
    attachments: ["att-fake-1", "att-fake-2"],
  });
  const item = userItem(store.get("s-1"));
  expect(item).toMatchObject({
    kind: "user",
    text: "look at these",
    uuid: "00000000-0000-4000-8000-00000000fake",
  });
  expect(item?.images).toEqual([
    { name: "fake-shot.png", mediaType: "image/png", bytes: 1234, previewDataUrl: PREVIEW },
  ]);
  expect(item?.files).toEqual([{ kind: "file", name: "fake-notes.txt" }]);
});
