import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

const load = vi.hoisted(() => ({ calls: 0 }));

vi.mock("../../src/api", () => ({
  resolvePath: vi.fn(() => Promise.resolve(null)),
  openPath: vi.fn(),
  revealPath: vi.fn(),
}));
vi.mock("../../src/markdownGfm", async () => {
  load.calls += 1;
  if (load.calls === 1) throw new Error("fake chunk failure");
  return vi.importActual("../../src/markdownGfm");
});

afterEach(cleanup);

const table = "| a | b |\n| - | - |\n| 1 | 2 |";

test("a_failed_syntax_load_is_asked_again", async () => {
  const { MarkdownText } = await import("../../src/MarkdownText");
  const first = render(<MarkdownText text={table} links={false} />);
  await waitFor(() => expect(load.calls).toBe(1));
  expect(first.container.querySelector("table")).toBeNull();
  first.unmount();

  const second = render(<MarkdownText text={table} links={false} />);
  await waitFor(() => expect(second.container.querySelector("table")).not.toBeNull());
  expect(load.calls).toBe(2);
});
