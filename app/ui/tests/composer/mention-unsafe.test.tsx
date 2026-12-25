import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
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

test("paths_that_cannot_be_written_safely_are_left_out", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue({
    files: [
      { path: 'src/fake "quoted".ts', kind: "file" },
      { path: "src/fake\nline.ts", kind: "file" },
      { path: "src/fake\u202Egpj.ts", kind: "file" },
      { path: "src/fake-safe.ts", kind: "file" },
    ],
    truncated: false,
    repo: true,
  });
  const props = {
    sessionKey: "s-unsafe",
    cwd: "/repo",
    running: false,
    onSend: vi.fn(),
    onInterrupt: vi.fn(),
  } as unknown as ComponentProps<typeof Composer>;
  render(<Composer {...props} />);
  const box = screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
  fireEvent.change(box, { target: { value: "@fake" } });
  await act(async () => {
    await vi.advanceTimersByTimeAsync(60);
  });

  const list = screen.getByRole("listbox", { name: "Files and folders" });
  const options = within(list).getAllByRole("option");
  expect(options).toHaveLength(1);
  expect(options[0].textContent).toContain("src/fake-safe.ts");
});
