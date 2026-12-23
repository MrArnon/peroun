import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { assistantTool, push, setup } from "./helpers";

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

test("written_file_links_once_the_tool_finishes", async () => {
  const api = await import("../../src/api");
  const file = "/tmp/project/new.txt";
  let exists = false;
  setup((_cwd, path) => (exists && path === file ? path : null));
  push(assistantTool("Write", { file_path: file, content: "hello" }));
  await waitFor(() => expect(api.resolvePath).toHaveBeenCalledWith("/tmp/project", file));
  expect(screen.queryByRole("link", { name: file })).not.toBeInTheDocument();

  exists = true;
  push({ kind: "toolResult", toolUseId: "t1", text: "File created", isError: false });
  const links = await screen.findAllByRole("link", { name: file });
  expect(links.length).toBeGreaterThan(0);
});

test("a_refused_open_drops_the_link", async () => {
  const api = await import("../../src/api");
  const file = "/tmp/project/gone.txt";
  let exists = true;
  setup((_cwd, path) => (exists && path === file ? path : null));
  push(assistantTool("Read", { file_path: file }));
  const link = await screen.findByRole("link", { name: file });

  exists = false;
  vi.mocked(api.openPath).mockRejectedValue(new Error("not found"));
  fireEvent.click(link);
  await waitFor(() => expect(screen.queryByRole("link", { name: file })).not.toBeInTheDocument());
  expect(screen.queryByRole("button", { name: `Reveal ${file}` })).not.toBeInTheDocument();
  expect(screen.getByText(file)).toBeInTheDocument();
});
