import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { api } from "../src/api";
import { TranscriptView } from "../src/TranscriptView";

vi.mock("../src/api", () => ({ api: { getTranscript: vi.fn() } }));

const getTranscript = vi.mocked(api.getTranscript) as unknown as ReturnType<typeof vi.fn>;

beforeEach(() => {
  getTranscript.mockReset();
});

afterEach(cleanup);

test("renders_markdown_text", async () => {
  getTranscript.mockResolvedValue([
    { kind: "user", text: "plain question", ts: 1 },
    { kind: "assistant", text: "this is **bold** answer", ts: 2 },
  ]);
  render(<TranscriptView sessionId="s1" />);
  const strong = await screen.findByText("bold");
  expect(strong.tagName).toBe("STRONG");
  expect(getTranscript).toHaveBeenCalledWith("s1");
  expect(screen.getAllByTestId("transcript-item")).toHaveLength(2);
});

test("tool_call_collapsed_then_expands", async () => {
  getTranscript.mockResolvedValue([
    { kind: "toolCall", name: "Read", summary: "/tmp/a.txt", ts: 1 },
    { kind: "toolResult", text: "secret file body", isError: false },
  ]);
  render(<TranscriptView sessionId="s1" />);
  const button = await screen.findByRole("button", { name: "Read /tmp/a.txt" });
  expect(button).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByText("secret file body")).not.toBeInTheDocument();
  fireEvent.click(button);
  await waitFor(() => expect(button).toHaveAttribute("aria-expanded", "true"));
  expect(screen.getByText("secret file body")).toBeInTheDocument();
});

test("ten_thousand_items_keep_dom_under_200_rows", async () => {
  const items = Array.from({ length: 10_000 }, (_, i) => ({
    kind: "user" as const,
    text: `message number ${i}`,
    ts: i,
  }));
  getTranscript.mockResolvedValue(items);
  render(<TranscriptView sessionId="s1" />);
  await screen.findByText("message number 0");
  const rows = screen.getAllByTestId("transcript-item").length;
  expect(rows).toBeGreaterThan(0);
  expect(rows).toBeLessThanOrEqual(200);
});
