import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import * as api from "../../src/api";
import { VIEWS } from "../../src/viewer/kinds";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  fakeFile,
  holdView,
  installViews,
  lastProps,
  seen,
  settle,
  stampOf,
  tabProps,
  viewState,
} from "./helpers";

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
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

async function openWith(file: ViewerFile) {
  vi.mocked(api.viewerOpen).mockResolvedValue(file);
  render(<ViewerView {...tabProps({ path: file.path })} />);
  await settle();
}

const tableFile = fakeFile({
  id: "v-fake-table",
  path: "/r/data/fake-rows.csv",
  name: "fake-rows.csv",
  relative: "data/fake-rows.csv",
  kind: "table",
  language: "csv",
  bytes: 3_400_000,
});

test("kind_view_is_lazy", async () => {
  const release = holdView(VIEWS, "table");
  vi.mocked(api.viewerOpen).mockResolvedValue(tableFile);
  vi.mocked(viewerApi.viewerStat).mockResolvedValue(stampOf(tableFile));
  const openFile = vi.fn();
  render(
    <ViewerView
      {...tabProps({ path: tableFile.path, line: 12, mode: "file", cwd: "/r", openFile })}
    />,
  );
  await settle();
  expect(screen.getByText("Loading…")).toBeInTheDocument();
  expect(screen.queryByTestId("kind-view")).not.toBeInTheDocument();

  await act(async () => release());
  await settle();
  expect(screen.getByTestId("kind-view")).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
  const props = lastProps();
  expect(props.file).toEqual(tableFile);
  expect(props.line).toBe(12);
  expect(props.mode).toBe("file");
  expect(props.cwd).toBe("/r");
  expect(props.visible).toBe(true);
  expect(typeof props.reloadKey).toBe("number");
  props.openFile("/r/data/other-fake.csv", { line: 3 });
  expect(openFile).toHaveBeenCalledWith("/r/data/other-fake.csv", { line: 3 });
});

test("other_and_too_large_offer_the_default_app", async () => {
  await openWith(fakeFile({ kind: "other", name: "fake.bin", path: "/r/fake.bin" }));
  expect(screen.getByText("This file is not shown here")).toBeInTheDocument();
  const first = screen.getAllByRole("button", { name: "Open in default app" });
  fireEvent.click(first[first.length - 1]);
  await settle();
  expect(api.viewerOpenDefault).toHaveBeenCalledWith("v-fake-1");

  cleanup();
  vi.mocked(api.viewerOpenDefault).mockClear();
  seen.length = 0;
  await openWith(
    fakeFile({
      id: "v-fake-2",
      kind: "pdf",
      name: "fake.pdf",
      path: "/r/fake.pdf",
      tooLarge: true,
    }),
  );
  expect(screen.getByText("Too large to show here")).toBeInTheDocument();
  expect(screen.queryByTestId("kind-view")).not.toBeInTheDocument();
  expect(seen).toHaveLength(0);
  const second = screen.getAllByRole("button", { name: "Open in default app" });
  fireEvent.click(second[second.length - 1]);
  await settle();
  expect(api.viewerOpenDefault).toHaveBeenCalledWith("v-fake-2");
});

test("errors_are_fixed_lines", async () => {
  vi.mocked(api.viewerOpen).mockRejectedValue("Peroun cannot open this file here");
  render(<ViewerView {...tabProps({ path: "/r/fake-denied.ts" })} />);
  await settle();
  expect(screen.getByText("Peroun cannot open this file here")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Open in default app" })).not.toBeInTheDocument();

  cleanup();
  vi.spyOn(console, "error").mockImplementation(() => {});
  viewState.throwing = true;
  await openWith(fakeFile());
  expect(screen.getByText("This view could not be shown")).toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: "Reload" }).length).toBeGreaterThan(0);
});
