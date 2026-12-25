import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Attachment } from "../../src/agent-types";
import * as api from "../../src/api";
import { clearPendingAttachments, setPendingAttachments } from "../../src/chat/attachments/pending";
import { Composer } from "../../src/chat/Composer";

vi.mock("../../src/api");
vi.mock("../../src/chat/attachments/attaching", () => {
  throw new Error("fake chunk failure");
});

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

beforeEach(() => {
  clearPendingAttachments("s-1");
  vi.mocked(api.attachmentPick).mockReset().mockResolvedValue([]);
  vi.mocked(api.attachmentRemove).mockReset().mockResolvedValue(undefined);
});

afterEach(cleanup);

test("without_the_attaching_code_chips_stay_visible_and_adds_are_undone", async () => {
  setPendingAttachments("s-1", [fileAtt(1)]);
  const props = {
    sessionKey: "s-1",
    cwd: "/fake/work",
    running: false,
    onSend: vi.fn(),
    onInterrupt: vi.fn(),
  } as unknown as ComponentProps<typeof Composer>;
  render(<Composer {...props} />);
  const list = screen.getByRole("list", { name: "Attachments" });
  expect(within(list).getByText("fake-1.txt")).toBeInTheDocument();

  vi.mocked(api.attachmentPick).mockResolvedValueOnce([fileAtt(2)]);
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Attach files" }));
  });
  await waitFor(() =>
    expect(
      screen.getAllByRole("status").some((el) => el.textContent === "Could not attach that."),
    ).toBe(true),
  );
  await waitFor(() => expect(api.attachmentRemove).toHaveBeenCalledWith("s-1", "att-fake-2"));
  expect(within(list).getAllByRole("listitem")).toHaveLength(1);
  expect(screen.getByRole("button", { name: "Send" })).toBeEnabled();
});
