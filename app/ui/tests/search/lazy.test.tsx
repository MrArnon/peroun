import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { SearchSlot } from "../../src/search/SearchSlot";

const loads = vi.hoisted(() => ({ count: 0 }));

vi.mock("../../src/search/SearchPanel", () => {
  loads.count += 1;
  const SearchPanel = () => <p>Fake search panel</p>;
  return { default: SearchPanel, SEARCH_DELAY_MS: 300 };
});

afterEach(cleanup);

test("search_panel_is_lazy", async () => {
  expect(loads.count).toBe(0);
  render(<SearchSlot folder="/fake/repo" openFile={vi.fn()} visible />);
  expect(await screen.findByText("Fake search panel")).toBeInTheDocument();
  expect(loads.count).toBe(1);
});
