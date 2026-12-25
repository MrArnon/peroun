// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Attachment } from "../../src/agent-types";
import * as api from "../../src/api";
import { clearPendingAttachments } from "../../src/chat/attachments/pending";
import { Composer } from "../../src/chat/Composer";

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

beforeEach(() => {
  clearPendingAttachments("s-1");
  vi.mocked(api.attachmentPick).mockReset().mockResolvedValue([alpha]);
  vi.mocked(api.attachmentAddImage).mockReset();
  vi.mocked(api.attachmentAddPaths).mockReset().mockResolvedValue([]);
  vi.mocked(api.attachmentRemove).mockReset().mockResolvedValue(undefined);
});

afterEach(cleanup);

async function mountWithChip() {
  const props = {
    sessionKey: "s-1",
    cwd: "/fake/work",
    running: false,
    onSend: vi.fn(),
    onInterrupt: vi.fn(),
  } as unknown as Props;
  render(<Composer {...props} />);
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Attach files" }));
  });
  return await screen.findByRole("button", { name: "Preview alpha.png" });
}

async function openPreview() {
  const chipButton = await mountWithChip();
  chipButton.focus();
  fireEvent.click(chipButton);
  const dialog = await screen.findByRole("dialog", { name: "Image preview" });
  return { chipButton, dialog };
}

const focused = () => document.activeElement as HTMLElement;

test("preview_opens_and_returns_focus", async () => {
  const { chipButton, dialog } = await openPreview();
  const image = within(dialog).getByRole("img", { name: "alpha.png" });
  expect(image).toHaveAttribute("src", alpha.previewDataUrl);
  expect(within(dialog).getAllByText("alpha.png").length).toBeGreaterThan(0);
  expect(dialog.textContent).toContain("830 KB");
  expect(dialog.textContent).toContain("4 × 5 pixels");
  expect(within(dialog).getByRole("button", { name: "Close" })).toBeInTheDocument();

  await waitFor(() => expect(dialog.contains(focused())).toBe(true));
  fireEvent.keyDown(focused(), { key: "Escape" });
  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Image preview" })).not.toBeInTheDocument(),
  );
  await waitFor(() => expect(chipButton).toHaveFocus());
});

test("focus_stays_in_the_preview", async () => {
  const { chipButton, dialog } = await openPreview();
  const close = within(dialog).getByRole("button", { name: "Close" });

  close.focus();
  fireEvent.keyDown(close, { key: "Tab" });
  expect(dialog.contains(focused())).toBe(true);

  close.focus();
  fireEvent.keyDown(close, { key: "Tab", shiftKey: true });
  expect(dialog.contains(focused())).toBe(true);

  fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Image preview" })).not.toBeInTheDocument(),
  );
  await waitFor(() => expect(chipButton).toHaveFocus());
});

test("preview_is_lazy", () => {
  const source = (rel: string): string =>
    readFileSync(
      new URL(import.meta.url.replace(/tests\/composer\/[^/]+$/, `src/chat/${rel}`)),
      "utf8",
    );
  const staticImport = /import\s+(?!type\b)[^;]*?from\s*["'][^"']*ImagePreview(\.tsx?)?["']/;
  const bareImport = /import\s*["'][^"']*ImagePreview(\.tsx?)?["']/;
  for (const rel of ["Composer.tsx", "attachments/AttachmentChips.tsx"]) {
    const text = source(rel);
    expect(staticImport.test(text), rel).toBe(false);
    expect(bareImport.test(text), rel).toBe(false);
  }
  expect(source("attachments/PreviewSlot.tsx")).toMatch(
    /import\(\s*["']\.\/ImagePreview(\.tsx)?["']\s*\)/,
  );
});
