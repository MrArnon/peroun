import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { CodeBlock } from "../../src/viewer/tokens/CodeBlock";
import { tokenize } from "../../src/viewer/tokens/tokenize";

vi.mock("../../src/viewer/tokens/tokenize", () => ({ tokenize: vi.fn() }));

afterEach(cleanup);

test("code_block_highlights", async () => {
  vi.mocked(tokenize).mockResolvedValue([
    [
      { text: "let", type: "keyword" },
      { text: " x = ", type: null },
      { text: "1", type: "number" },
    ],
  ]);
  const { container } = render(<CodeBlock text="let x = 1" language="typescript" />);
  await waitFor(() =>
    expect(container.querySelector("pre code span.tok.tok-keyword")).not.toBeNull(),
  );
  expect(container.querySelector("pre code span.tok.tok-keyword")?.textContent).toBe("let");
  expect(container.querySelector("pre code span.tok.tok-number")?.textContent).toBe("1");
  expect(container.querySelector("pre code")?.textContent).toBe("let x = 1");
  expect(container.querySelector('[aria-hidden="true"]')).toBeNull();
});
