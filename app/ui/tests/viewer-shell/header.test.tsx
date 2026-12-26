import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import * as api from "../../src/api";
import { kindLabel, location } from "../../src/viewer/header/Header";
import { VIEWS } from "../../src/viewer/kinds";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import { fakeFile, flush, installViews, settle, stampOf, tabProps } from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/kinds", () => ({ VIEWS: {} }));
vi.mock("../../src/viewer/tokens/languages", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  languageFor: vi.fn((hint: string | null) => (hint === "ts" ? "typescript" : null)),
  languageName: vi.fn((language: string | null) =>
    language === "typescript" ? "TypeScript" : null,
  ),
}));

beforeEach(() => {
  vi.useFakeTimers();
  installViews(VIEWS);
  vi.mocked(api.viewerOpen).mockReset().mockResolvedValue(fakeFile());
  vi.mocked(api.viewerClose).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(stampOf(fakeFile()));
  vi.mocked(viewerApi.viewerReveal).mockReset().mockResolvedValue(undefined);
  vi.mocked(viewerApi.viewerQuickLook).mockReset().mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

async function openWith(file: ViewerFile) {
  vi.mocked(api.viewerOpen).mockResolvedValue(file);
  render(<ViewerView {...tabProps({ path: file.path })} />);
  await settle();
}

test("opens_the_file_and_shows_its_header", async () => {
  let answer: (file: ViewerFile) => void = () => {};
  vi.mocked(api.viewerOpen).mockReturnValue(
    new Promise<ViewerFile>((resolve) => {
      answer = resolve;
    }),
  );
  render(<ViewerView {...tabProps()} />);
  expect(api.viewerOpen).toHaveBeenCalledWith("/r/src/beta.ts");
  const statuses = screen.getAllByRole("status");
  expect(statuses.some((s) => s.textContent?.includes("Opening…"))).toBe(true);

  await act(async () => answer(fakeFile()));
  await settle();

  const bar = screen.getByRole("toolbar", { name: "beta.ts" });
  expect(within(bar).getByText("beta.ts")).toBeInTheDocument();
  expect(within(bar).getByText("src/beta.ts")).toBeInTheDocument();
  expect(within(bar).getByText("Code · TypeScript")).toBeInTheDocument();
  expect(within(bar).getByText("12 KB")).toBeInTheDocument();
  for (const name of ["Open in default app", "Show in folder", "Quick preview", "Reload"]) {
    expect(within(bar).getByRole("button", { name })).toBeInTheDocument();
  }
  expect(screen.queryByText("Opening…")).not.toBeInTheDocument();
});

test("location_is_relative_inside_the_folder", () => {
  expect(location(fakeFile({ relative: "src/beta.ts" }))).toBe("src/beta.ts");
  expect(location(fakeFile({ relative: null }))).toBe("/r/src/beta.ts");
  expect(location(fakeFile({ path: "C:\\r\\src\\beta.ts", relative: null }))).toBe(
    "C:\\r\\src\\beta.ts",
  );
});

test("kind_labels", () => {
  const table = (name: string, hint: string) =>
    kindLabel(fakeFile({ kind: "table", name, path: `/r/${name}`, language: hint }));
  expect(table("fake.csv", "csv")).toBe("Table · CSV");
  expect(table("fake.tab", "tab")).toBe("Table · TSV");
  expect(table("fake.parquet", "parquet")).toBe("Table · Parquet");
  expect(table("fake.xlsb", "xlsb")).toBe("Table · Spreadsheet");
  expect(table("fake-rows.dat", "dat")).toBe("Table");
  expect(
    kindLabel(fakeFile({ name: "fake.zzfake", path: "/r/fake.zzfake", language: "zzfake" })),
  ).toBe("Code");
});

test("header_buttons_call_the_core", async () => {
  await openWith(fakeFile());
  const bar = screen.getByRole("toolbar", { name: "beta.ts" });

  fireEvent.click(within(bar).getByRole("button", { name: "Open in default app" }));
  fireEvent.click(within(bar).getByRole("button", { name: "Show in folder" }));
  fireEvent.click(within(bar).getByRole("button", { name: "Quick preview" }));
  await settle();
  expect(api.viewerOpenDefault).toHaveBeenCalledWith("v-fake-1");
  expect(viewerApi.viewerReveal).toHaveBeenCalledWith("v-fake-1");
  expect(viewerApi.viewerQuickLook).toHaveBeenCalledWith("v-fake-1");

  vi.mocked(viewerApi.viewerQuickLook).mockClear();
  const reload = within(bar).getByRole("button", { name: "Reload" });
  reload.focus();
  fireEvent.keyDown(reload, { key: "y", code: "KeyY", metaKey: true });
  await settle();
  expect(viewerApi.viewerQuickLook).toHaveBeenCalledTimes(1);
  expect(viewerApi.viewerQuickLook).toHaveBeenCalledWith("v-fake-1");

  vi.mocked(viewerApi.viewerReveal).mockRejectedValue("The file could not be read");
  fireEvent.click(within(bar).getByRole("button", { name: "Show in folder" }));
  await settle();
  expect(screen.getByText("The file could not be read")).toBeInTheDocument();
  await flush(5_000);
  expect(screen.getByText("The file could not be read")).toBeInTheDocument();
  await flush(1_100);
  expect(screen.queryByText("The file could not be read")).not.toBeInTheDocument();

  cleanup();
  vi.mocked(viewerApi.viewerQuickLook).mockClear();
  await openWith(fakeFile({ quickLook: false }));
  const plain = screen.getByRole("toolbar", { name: "beta.ts" });
  const again = within(plain).getByRole("button", { name: "Reload" });
  again.focus();
  fireEvent.keyDown(again, { key: "y", code: "KeyY", metaKey: true });
  await settle();
  expect(viewerApi.viewerQuickLook).not.toHaveBeenCalled();
});

test("quick_preview_only_when_offered", async () => {
  await openWith(fakeFile({ quickLook: false }));
  const bar = screen.getByRole("toolbar", { name: "beta.ts" });
  expect(within(bar).queryByRole("button", { name: "Quick preview" })).not.toBeInTheDocument();
  expect(within(bar).getByRole("button", { name: "Show in folder" })).toBeInTheDocument();
});

test("names_are_inert", async () => {
  const name = "<img src=x onerror=alert(1)>.md";
  await openWith(
    fakeFile({
      name,
      path: `/r/notes/${name}`,
      relative: `notes/${name}`,
      kind: "markdown",
      language: "md",
    }),
  );
  const bar = screen.getByRole("toolbar", { name });
  expect(within(bar).getByText(name)).toBeInTheDocument();
  expect(within(bar).getByText(`notes/${name}`)).toBeInTheDocument();
  expect(document.querySelector("img")).toBeNull();
});
