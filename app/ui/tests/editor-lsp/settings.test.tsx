import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { FOLDER, language, mocked, PROGRAM, resetApi } from "./harness";

vi.mock("../../src/editor/editorApi", async () => (await import("./mocks")).editorApiMock());
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(() => new Promise(() => {})),
}));

beforeEach(resetApi);
afterEach(cleanup);

test("language_settings_list_programs_and_folders", async () => {
  mocked("lspLanguages").mockResolvedValue([
    language(),
    language({
      group: "fakelang",
      name: "Fakelang",
      programs: ["fake-fakelang-ls"],
      found: null,
      hint: "fake-install fake-fakelang-ls",
    }),
  ]);
  mocked("lspFolders").mockResolvedValue([FOLDER]);
  const LanguageSettings = (await import("../../src/editor/lsp/LanguageSettings")).default;
  render(<LanguageSettings />);

  expect((await screen.findAllByText(/Python/)).length).toBeGreaterThan(0);
  // The Settings fold gives the heading now.
  expect(screen.queryByRole("heading", { name: "Language servers" })).toBeNull();
  expect(screen.getAllByText(new RegExp(PROGRAM)).length).toBeGreaterThan(0);
  expect(screen.getAllByText(/Fakelang/).length).toBeGreaterThan(0);
  expect(screen.getByText(/Not found/)).toBeInTheDocument();
  expect(screen.getByText("fake-install fake-fakelang-ls").closest("code")).not.toBeNull();
  expect(screen.queryByRole("button", { name: /Use the default/ })).toBeNull();

  const choose = screen.getAllByRole("button", { name: /^Choose program…/ });
  expect(choose).toHaveLength(2);
  await act(async () => fireEvent.click(choose[1]));
  await waitFor(() => expect(mocked("lspPickProgram")).toHaveBeenCalledWith("fakelang"));
  expect(mocked("lspPickProgram")).toHaveBeenCalledTimes(1);

  expect(screen.getByText(/Folders with language features/)).toBeInTheDocument();
  expect(screen.getByText(new RegExp(FOLDER))).toBeInTheDocument();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: /^Turn off/ })));
  await waitFor(() => expect(mocked("lspSetFolder")).toHaveBeenCalledWith(FOLDER, false));
});
