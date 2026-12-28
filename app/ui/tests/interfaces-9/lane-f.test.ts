import { cleanup, render } from "@testing-library/react";
import { createElement } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

const mocks = vi.hoisted(() => ({ notifySend: vi.fn(), invoke: vi.fn() }));

vi.mock("../../src/api", () => ({ notifySend: mocks.notifySend }));
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...(await original<object>()),
  invoke: mocks.invoke,
}));

import { notifyAttention } from "../../src/notify";
import NoticeSlot from "../../src/workspace/toast/NoticeSlot";

beforeEach(() => {
  localStorage.clear();
  mocks.notifySend.mockReset().mockResolvedValue({ outcome: "sent" });
  mocks.invoke
    .mockReset()
    .mockImplementation((command: string) =>
      Promise.resolve(command === "plugin:window|is_focused" ? false : undefined),
    );
});

afterEach(cleanup);

test("notice_slot_stub_renders_nothing", () => {
  const onShow = vi.fn();
  const asks = [{ sessionKey: "k-fake-1", title: "Fake session", state: "needsYou", seq: 1 }];
  const { container } = render(createElement(NoticeSlot, { asks: asks as never, onShow }));
  expect(container).toBeEmptyDOMElement();
  expect(onShow).not.toHaveBeenCalled();
});

test("notify_takes_the_key_and_sends_as_before", async () => {
  await notifyAttention("Fake session", "needsYou", true, "k-fake-1");
  expect(mocks.notifySend).toHaveBeenCalledTimes(1);
  expect(mocks.notifySend).toHaveBeenLastCalledWith("needsYou", "Fake session");
  expect(mocks.invoke).toHaveBeenCalledWith("plugin:window|is_focused", { label: "main" });
});
