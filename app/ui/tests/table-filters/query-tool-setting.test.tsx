import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as setting from "../../src/viewer/table/QueryToolSetting";
import * as viewerApi from "../../src/viewer/viewerApi";
import { bodyText, fakeTool, resetCore } from "./helpers";

vi.mock("../../src/viewer/viewerApi");

const exported: Record<string, unknown> = setting;
const QueryToolSetting = (exported.default ?? exported.QueryToolSetting) as ComponentType;

beforeEach(() => {
  resetCore();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const choose = () => screen.getByRole("button", { name: /^Choose(…|\.\.\.)$/ });
const useFound = () => screen.queryByRole("button", { name: "Use found" });

const FOUND = fakeTool();
const CHOSEN = fakeTool({ path: "/fake/chosen/duckdb", version: "1.8.8", chosen: true });

test("query_tool_setting_shows_and_chooses", async () => {
  vi.mocked(viewerApi.queryTool).mockResolvedValue(FOUND);
  vi.mocked(viewerApi.queryToolPick).mockResolvedValue(CHOSEN);
  vi.mocked(viewerApi.queryToolReset).mockResolvedValue(FOUND);
  render(<QueryToolSetting />);
  await waitFor(() =>
    expect(bodyText()).toMatch(/Query tool: duckdb 1\.9\.9 at \/fake\/bin\/duckdb/),
  );
  expect(viewerApi.queryTool).toHaveBeenCalled();
  expect(useFound()).toBeNull();
  expect(bodyText()).not.toMatch(/too old/);

  fireEvent.click(choose());
  await waitFor(() =>
    expect(bodyText()).toMatch(/Query tool: duckdb 1\.8\.8 at \/fake\/chosen\/duckdb/),
  );
  expect(viewerApi.queryToolPick).toHaveBeenCalledTimes(1);
  expect(viewerApi.queryToolPick).toHaveBeenCalledWith();

  const reset = useFound();
  expect(reset).not.toBeNull();
  fireEvent.click(reset as HTMLElement);
  await waitFor(() => expect(bodyText()).toMatch(/at \/fake\/bin\/duckdb/));
  expect(viewerApi.queryToolReset).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(useFound()).toBeNull());

  cleanup();
  vi.mocked(viewerApi.queryTool).mockResolvedValue(
    fakeTool({ found: false, path: null, version: null, usable: false, line: null }),
  );
  render(<QueryToolSetting />);
  await waitFor(() => expect(bodyText()).toMatch(/No query tool found/));
  expect(bodyText()).not.toMatch(/Query tool: duckdb/);
  expect(choose()).toBeEnabled();
  expect(useFound()).toBeNull();

  cleanup();
  vi.mocked(viewerApi.queryTool).mockResolvedValue(
    fakeTool({
      path: "/fake/old/duckdb",
      version: "1.1.3",
      usable: false,
      line: "This query tool is too old for safe use here",
      chosen: true,
    }),
  );
  render(<QueryToolSetting />);
  await waitFor(() => expect(bodyText()).toMatch(/This query tool is too old for safe use here/));
  expect(bodyText()).toMatch(/Query tool: duckdb 1\.1\.3 at \/fake\/old\/duckdb/);
  expect(useFound()).not.toBeNull();
});
