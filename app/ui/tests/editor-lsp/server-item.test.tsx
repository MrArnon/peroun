import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import type { ServerState, ServerStatus } from "../../src/api";
import { stubLayout } from "../helpers/editor";
import {
  DOC_ID,
  emit,
  findStatus,
  mocked,
  mountEditor,
  resetApi,
  status,
  statusWith,
} from "./harness";

vi.mock("../../src/editor/editorApi", async () => (await import("./mocks")).editorApiMock());
vi.mock("@tauri-apps/api/event", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/event")>()),
  ...(await import("./mocks")).eventMock(),
}));
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(() => new Promise(() => {})),
}));
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(() => new Promise(() => {})),
}));

beforeAll(stubLayout);
beforeEach(resetApi);
afterEach(cleanup);

async function send(state: ServerState, pattern: RegExp, over: Partial<ServerStatus> = {}) {
  return waitFor(() => {
    emit("lsp://status", status(state, over));
    const item = statusWith(pattern);
    expect(item).not.toBeNull();
    return item as HTMLElement;
  });
}

async function menuItem(name: string): Promise<HTMLElement> {
  const find = () =>
    screen.queryByRole("menuitem", { name }) ?? screen.queryByRole("button", { name });
  if (!find()) {
    const item = statusWith(/python/i);
    const opener =
      (item &&
        within(item)
          .queryAllByRole("button")
          .find((b) => !/restart|turn on/i.test(b.textContent ?? ""))) ??
      item;
    if (opener) await act(async () => fireEvent.click(opener));
  }
  return waitFor(() => {
    const found = find();
    expect(found).not.toBeNull();
    return found as HTMLElement;
  });
}

test("server_item_follows_status", async () => {
  mocked("lspOutput").mockResolvedValue("fake output line\n<b>x</b> fake log");
  await mountEditor();
  await findStatus(/starting python/i);

  await send("indexing", /indexing 40%/i, { progress: 40 });
  await waitFor(() => {
    emit("lsp://status", status("ready"));
    const item = statusWith(/python/i);
    expect(item?.textContent).not.toMatch(/starting|indexing|stopped/i);
  });
  expect(screen.queryAllByText(/indexing 40%/i)).toHaveLength(0);

  const reason = "fake reason: the server ended";
  const stopped = await send("stopped", /python stopped/i, { message: reason });
  const titled = stopped.querySelector(`[title="${reason}"]`) ?? stopped.closest("[title]");
  expect(titled?.getAttribute("title")).toBe(reason);
  act(() => emit("lsp://status", status("indexing", { root: "/fake/elsewhere", progress: 90 })));
  expect(screen.queryAllByText(/indexing 90%/i)).toHaveLength(0);

  const restart = screen.getAllByRole("button", { name: /^Restart$/ })[0];
  await act(async () => fireEvent.click(restart));
  await waitFor(() => expect(mocked("lspRestart")).toHaveBeenCalledWith(DOC_ID));

  await act(async () => fireEvent.click(await menuItem("Show output")));
  await waitFor(() => expect(mocked("lspOutput")).toHaveBeenCalledWith(DOC_ID));
  const dialog = await screen.findByRole("dialog");
  await waitFor(() => expect(dialog.textContent).toContain("fake output line"));
  expect(dialog.textContent).toContain("<b>x</b> fake log");
  expect(dialog.querySelector("b")).toBeNull();
  expect(dialog.querySelector("pre")).not.toBeNull();
});
