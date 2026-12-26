import { diagnosticCount } from "@codemirror/lint";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import { ServerItem } from "../../src/editor/lsp/ServerItem";
import { shown } from "../../src/editor/lsp/shown";
import { key, stubLayout } from "../helpers/editor";
import {
  DOC_ID,
  emit,
  FOLDER,
  findStatus,
  language,
  lspDoc,
  mocked,
  mountEditor,
  resetApi,
  status,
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

const RLO = "\u202E";

test("hidden_characters_show_as_marks", () => {
  expect(shown(`a${RLO}b\u200Bc`)).toBe("a<U+202E>b<U+200B>c");
  expect(shown("a\tb\r\nc")).toBe("a\tb\nc");
});

test("diagnostic_messages_mark_bidi_characters", async () => {
  const { view } = await mountEditor();
  await findStatus(/starting python/i);
  const item = {
    range: { start: { line: 0, character: 0 }, end: { line: 0, character: 5 } },
    severity: "error" as const,
    message: `fake ${RLO}rorre`,
    source: null,
    code: null,
  };
  await waitFor(() => {
    emit("lsp://diagnostics", { docId: DOC_ID, version: 1, items: [item] });
    expect(diagnosticCount(view.state)).toBe(1);
  });
  act(() => {
    key(view, "F8");
  });
  await waitFor(() => expect(document.body.textContent).toContain("fake <U+202E>rorre"));
  expect(document.body.textContent).not.toContain(RLO);
});

test("settings_mark_paths_and_show_programs_as_code", async () => {
  mocked("lspLanguages").mockResolvedValue([language({ found: `/fake/bin/${RLO}sl-yp` })]);
  mocked("lspFolders").mockResolvedValue([`${FOLDER}${RLO}x`]);
  const LanguageSettings = (await import("../../src/editor/lsp/LanguageSettings")).default;
  render(<LanguageSettings />);
  const program = await screen.findByText("/fake/bin/<U+202E>sl-yp");
  expect(program.tagName).toBe("CODE");
  expect(screen.getByText(`${FOLDER}<U+202E>x`)).toBeInTheDocument();
});

test("server_menu_moves_with_arrows_and_returns_focus", () => {
  const onRestart = vi.fn();
  render(
    <ServerItem
      status={status("stopped", { message: `fake ${RLO}reason` })}
      name="Python"
      programs={[]}
      offerOn={false}
      onOn={() => {}}
      onRestart={onRestart}
      onOutput={() => {}}
    />,
  );
  const item = screen.getByRole("button", { name: /python stopped/i });
  expect(item.title).toBe("fake <U+202E>reason");
  fireEvent.click(item);
  const menu = screen.getByRole("menu");
  const [output, restart] = screen.getAllByRole("menuitem");
  expect(document.activeElement).toBe(output);
  fireEvent.keyDown(menu, { key: "ArrowDown" });
  expect(document.activeElement).toBe(restart);
  fireEvent.keyDown(menu, { key: "ArrowDown" });
  expect(document.activeElement).toBe(output);
  fireEvent.keyDown(menu, { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(item);
  fireEvent.click(item);
  fireEvent.click(screen.getAllByRole("menuitem")[1]);
  expect(onRestart).toHaveBeenCalledTimes(1);
  expect(document.activeElement).toBe(item);
});

test("restart_with_a_new_id_opens_again", async () => {
  mocked("lspRestart").mockResolvedValue({ ...lspDoc("starting"), docId: "fake-doc-2" });
  await mountEditor();
  await findStatus(/starting python/i);
  const opened = mocked("lspOpen").mock.calls.length;
  await waitFor(() => {
    emit("lsp://status", status("stopped", { message: "fake reason" }));
    expect(screen.getByRole("button", { name: /python stopped/i })).toBeInTheDocument();
  });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Restart" })));
  await waitFor(() => expect(mocked("lspClose")).toHaveBeenCalledWith("fake-doc-2"));
  await waitFor(() => expect(mocked("lspOpen").mock.calls.length).toBe(opened + 1));
});
