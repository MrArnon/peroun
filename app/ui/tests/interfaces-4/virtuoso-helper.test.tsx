import { cleanup, render, screen } from "@testing-library/react";
import { createRef } from "react";
import { Virtuoso, type VirtuosoHandle } from "react-virtuoso";
import { afterEach, expect, test, vi } from "vitest";
import { mockVirtuoso } from "../helpers/virtuoso";

vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());

afterEach(cleanup);

const Header = () => <p>Fake header</p>;
const Footer = () => <p>Fake footer</p>;

const shown = () => screen.queryAllByText(/^item \d+$/).map((el) => el.textContent);
const items = (first: number, last: number) =>
  Array.from({ length: last - first + 1 }, (_, i) => `item ${first + i}`);

test("virtuoso_helper_renders_the_chosen_range", () => {
  const list = mockVirtuoso();
  const rangeChanged = vi.fn();
  const ref = createRef<VirtuosoHandle>();
  render(
    <Virtuoso
      ref={ref}
      totalCount={1000}
      itemContent={(i) => <div>item {i}</div>}
      rangeChanged={rangeChanged}
      components={{ Header, Footer }}
    />,
  );
  expect(shown()).toEqual(items(0, 49));
  expect(rangeChanged).toHaveBeenLastCalledWith({ startIndex: 0, endIndex: 49 });
  expect(screen.getByText("Fake header")).toBeInTheDocument();
  expect(screen.getByText("Fake footer")).toBeInTheDocument();

  list.setRange(900, 950);
  expect(shown()).toEqual(items(900, 950));
  expect(rangeChanged).toHaveBeenLastCalledWith({ startIndex: 900, endIndex: 950 });

  list.setRange(990, 1200);
  expect(shown()).toEqual(items(990, 999));
  expect(rangeChanged).toHaveBeenLastCalledWith({ startIndex: 990, endIndex: 999 });

  ref.current?.scrollToIndex({ index: 39 });
  expect(list.scrolls()).toContainEqual({ index: 39 });
});
