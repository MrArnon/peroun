import { cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../workspace/helpers";
import { overview, TEXT_FALLBACK, TEXT_OTHER_AGENTS } from "./fixtures";
import { configMocks, resetConfigApi } from "./mocks";
import { follows, openTab, renderView, section, waitRead } from "./render";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () => (await import("./mocks")).createConfigApiMock());

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
});

afterEach(() => {
  cleanup();
});

test("provenance_fallback_is_said", async () => {
  configMocks.configOverview.mockResolvedValue(overview({ provenance: TEXT_FALLBACK }));
  await renderView();
  await waitRead();
  await openTab("Settings");
  const line = screen.getByText(TEXT_FALLBACK);
  expect(follows(line, section("Permissions"))).toBe(true);
  cleanup();

  configMocks.configOverview.mockResolvedValue(overview({ provenance: null }));
  await renderView();
  await waitRead(2);
  await openTab("Settings");
  expect(section("Permissions")).toBeInTheDocument();
  expect(screen.queryByText(TEXT_FALLBACK)).not.toBeInTheDocument();
});

test("other_agents_line", async () => {
  await renderView();
  await waitRead();
  await openTab("Settings");
  // The Other agents tab replaced this line.
  expect(screen.queryAllByText(TEXT_OTHER_AGENTS)).toHaveLength(0);
});
