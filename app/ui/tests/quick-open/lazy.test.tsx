import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { QuickOpenSlot } from "../../src/quickopen/QuickOpenSlot";

const loads = vi.hoisted(() => ({ count: 0 }));

vi.mock("../../src/api");
vi.mock("../../src/quickopen/QuickOpen", () => {
  loads.count += 1;
  const QuickOpen = () => <p>Fake quick open</p>;
  return { default: QuickOpen };
});

afterEach(cleanup);

test("quick_open_is_lazy", async () => {
  expect(loads.count).toBe(0);
  const base = { folder: "/fake/repo", recent: [], openFile: vi.fn(), onClose: vi.fn() };
  const view = render(<QuickOpenSlot open={false} {...base} />);
  await act(async () => {
    await new Promise((r) => setTimeout(r, 20));
  });
  expect(loads.count).toBe(0);
  expect(screen.queryByText("Fake quick open")).toBeNull();
  expect(view.container).toBeEmptyDOMElement();

  view.rerender(<QuickOpenSlot open {...base} />);
  expect(await screen.findByText("Fake quick open")).toBeInTheDocument();
  expect(loads.count).toBe(1);
});
