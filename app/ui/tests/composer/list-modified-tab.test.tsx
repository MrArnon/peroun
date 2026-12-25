import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { Composer } from "../../src/chat/Composer";

vi.mock("../../src/api");
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: () => Promise.resolve(() => {}) }),
}));

beforeEach(() => {
  vi.useFakeTimers();
  vi.mocked(api.workspaceFiles).mockReset();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("only_a_plain_tab_inserts_from_an_open_list", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue({
    files: [{ path: "fake-alpha.ts", kind: "file" }],
    truncated: false,
    repo: true,
  });
  const onChange = vi.fn();
  const props = {
    sessionKey: "s-tab",
    cwd: "/repo",
    value: "@fa",
    onChange,
    running: false,
    onSend: vi.fn(),
    onInterrupt: vi.fn(),
  } as unknown as ComponentProps<typeof Composer>;
  render(<Composer {...props} />);
  const box = screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
  box.focus();
  box.setSelectionRange(3, 3);
  fireEvent.select(box);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(60);
  });
  expect(screen.getByRole("listbox", { name: "Files and folders" })).toBeTruthy();

  for (const mods of [{ ctrlKey: true }, { altKey: true }, { metaKey: true }, { shiftKey: true }]) {
    const kept = fireEvent.keyDown(box, { key: "Tab", code: "Tab", ...mods });
    expect(kept, JSON.stringify(mods)).toBe(true);
  }
  expect(onChange).not.toHaveBeenCalled();

  fireEvent.keyDown(box, { key: "Tab", code: "Tab" });
  expect(onChange).toHaveBeenCalledWith("@fake-alpha.ts ");
});
