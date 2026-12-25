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

test("paths_the_core_would_refuse_to_attach_are_left_out", async () => {
  const unsafe = [
    "\u0085",
    "\u009b",
    "\u200b",
    "\u200d",
    "\u2028",
    "\u2029",
    "\u2060",
    "\u2064",
    "\ufeff",
  ];
  vi.mocked(api.workspaceFiles).mockResolvedValue({
    files: [
      ...unsafe.map((c) => ({ path: `src/fake${c}name.ts`, kind: "file" as const })),
      { path: "src/fake-safe.ts", kind: "file" },
    ],
    truncated: false,
    repo: true,
  });
  const props = {
    sessionKey: "s-unsafe-names",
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
