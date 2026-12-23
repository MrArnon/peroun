import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { findPathCandidates, parsePathRef } from "../../src/chat/links";
import { assistantText, assistantTool, push, setup } from "./helpers";

vi.mock("../../src/api", () => ({
  agentStart: vi.fn(),
  agentPrompt: vi.fn(),
  agentInterrupt: vi.fn(),
  agentSetMode: vi.fn(),
  agentRespond: vi.fn(),
  agentClose: vi.fn(),
  agentList: vi.fn(),
  onAgentEvent: vi.fn(),
  resolvePath: vi.fn(),
  openPath: vi.fn(),
  revealPath: vi.fn(),
}));

await import("../../src/api");

afterEach(cleanup);

const inside = new Set(["/tmp/project/a.txt", "src/main.rs", "docs/guide.md"]);
const resolveInside = (cwd: string, path: string) => (inside.has(path) ? `${cwd}/${path}` : null);

test("tool_row_path_is_link", async () => {
  const api = await import("../../src/api");
  setup((_cwd, path) => (path === "/tmp/project/a.txt" ? path : null));
  push(assistantTool("Read", { file_path: "/tmp/project/a.txt" }));

  const link = await screen.findByRole("link", { name: "/tmp/project/a.txt" });
  fireEvent.click(link);
  expect(api.openPath).toHaveBeenCalledWith("/tmp/project/a.txt");

  fireEvent.click(screen.getByRole("button", { name: "Reveal /tmp/project/a.txt" }));
  expect(api.revealPath).toHaveBeenCalledWith("/tmp/project/a.txt");
  expect(api.resolvePath).toHaveBeenCalledWith("/tmp/project", "/tmp/project/a.txt");
});

test("markdown_path_inside_folder_is_link", async () => {
  const api = await import("../../src/api");
  setup(resolveInside);
  push(assistantText("Look at src/main.rs and docs/guide.md for details."));

  const link = await screen.findByRole("link", { name: "src/main.rs" });
  expect(await screen.findByRole("link", { name: "docs/guide.md" })).toBeInTheDocument();
  fireEvent.click(link);
  expect(api.openPath).toHaveBeenCalledWith("/tmp/project/src/main.rs");
  expect(screen.getByRole("button", { name: "Reveal src/main.rs" })).toBeInTheDocument();
});

test("outside_and_missing_paths_not_linked", async () => {
  const api = await import("../../src/api");
  setup(resolveInside);
  push(assistantText("See src/main.rs, ../outside.txt and src/missing.rs please."));

  await screen.findByRole("link", { name: "src/main.rs" });
  await waitFor(() =>
    expect(api.resolvePath).toHaveBeenCalledWith("/tmp/project", "src/missing.rs"),
  );
  expect(screen.queryByRole("link", { name: "../outside.txt" })).not.toBeInTheDocument();
  expect(screen.queryByRole("link", { name: "src/missing.rs" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Reveal ../outside.txt" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Reveal src/missing.rs" })).not.toBeInTheDocument();
  expect(screen.getByText(/src\/missing\.rs/)).toBeInTheDocument();
});

test("path_line_parsed", () => {
  expect(parsePathRef("src/a.ts")).toEqual({ path: "src/a.ts", line: null });
  expect(parsePathRef("src/a.ts:12")).toEqual({ path: "src/a.ts", line: 12 });
  expect(parsePathRef("src/a.ts:12:3")).toEqual({ path: "src/a.ts", line: 12 });
  expect(parsePathRef("/abs/dir/b.rs:7")).toEqual({ path: "/abs/dir/b.rs", line: 7 });

  const found = findPathCandidates("Edit src/a.ts and README.md, see https://example.com/x/y now.");
  expect(found).toContain("src/a.ts");
  expect(found).toContain("README.md");
  expect(found.some((c) => c.includes("example.com"))).toBe(false);
  expect(found).not.toContain("Edit");
  expect(found).not.toContain("now");
});
