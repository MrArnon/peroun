import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Attachment } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import type { OutgoingMessage } from "../../src/chat/outgoing";
import { createChatStore } from "../../src/chat/sessionStore";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const outgoing: { next: OutgoingMessage | null } = { next: null };

vi.mock("../../src/chat/Composer", async (importOriginal) => {
  const original = await importOriginal<Record<string, unknown>>();
  return {
    ...original,
    Composer: (props: { onSend: (m: OutgoingMessage) => boolean | undefined }) => (
      <button type="button" onClick={() => outgoing.next && props.onSend(outgoing.next)}>
        Fake send
      </button>
    ),
  };
});

await import("../../src/api");

type Store = ReturnType<typeof createChatStore>;
type StoreEvent = Parameters<Store["dispatch"]>[1];

let store: Store;

async function idleMessage() {
  act(() => {
    store.dispatch(
      "s-1",
      { kind: "userPrompt", text: "alpha", uuid: "uuid-fake-1" } as StoreEvent,
      1,
    );
    store.dispatch("s-1", { kind: "turnEnd", isError: false, durationMs: 1 } as StoreEvent, 2);
  });
  await screen.findByRole("button", { name: "Message actions" });
}

const trigger = () => screen.getByRole("button", { name: "Message actions" });

beforeEach(() => {
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.agentRewindFiles = vi.fn().mockResolvedValue({ outcome: "cancelled" });
  store = createChatStore();
  outgoing.next = null;
  render(<ChatView sessionKey="s-1" title="Chat" cwd="/fake/work" store={store} />);
});

afterEach(cleanup);

test("pointer_presses_keep_focus_in_place", async () => {
  await idleMessage();
  expect(fireEvent.mouseDown(trigger())).toBe(false);
  fireEvent.click(trigger());
  const menu = screen.getByRole("menu");
  expect(trigger()).toHaveAttribute("aria-controls", menu.id);
  const item = within(menu).getByRole("menuitem", { name: "Rewind files to here" });
  expect(fireEvent.mouseDown(item)).toBe(false);
});

test("second_click_on_the_button_closes_the_menu", async () => {
  await idleMessage();
  fireEvent.click(trigger());
  fireEvent.click(trigger());
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(document.activeElement).toBe(trigger());
});

test("arrow_keys_on_the_button_open_the_menu", async () => {
  await idleMessage();
  fireEvent.keyDown(trigger(), { key: "ArrowUp" });
  const items = within(screen.getByRole("menu")).getAllByRole("menuitem");
  expect(document.activeElement).toBe(items[2]);
  fireEvent.keyDown(document.activeElement as Element, { key: "Escape" });
  fireEvent.keyDown(trigger(), { key: "ArrowDown" });
  expect(document.activeElement).toBe(within(screen.getByRole("menu")).getAllByRole("menuitem")[0]);
});

test("an_image_without_a_media_type_keeps_its_name", async () => {
  const image: Attachment = {
    id: "att-fake-1",
    kind: "image",
    name: "beta.png",
    path: null,
    mediaType: null,
    bytes: 7,
    width: null,
    height: null,
    previewDataUrl: null,
  };
  outgoing.next = { text: "gamma", attachments: [image] };
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Fake send" }));
  });
  const list = screen.getByRole("list", { name: "Attachments" });
  expect(within(list).getByText("beta.png")).toBeInTheDocument();
});
