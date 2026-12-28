import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { finished, lines } from "./fixtures";

const loads = vi.hoisted(() => ({ diff: 0 }));

vi.mock("../../src/chat/DiffView", async (importOriginal) => {
  loads.diff++;
  return importOriginal();
});

afterEach(cleanup);

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 50)));

const toggle = (expanded: boolean) => screen.getByRole("button", { expanded });

test("opening_a_file_change_loads_its_diff", async () => {
  const { ToolCard } = await import("../../src/chat/ToolCard");
  const edit = finished(
    "Edit",
    {
      file_path: "/fake/work/fake-load.txt",
      old_string: "fake keep\nfake old",
      new_string: "fake keep\nfake new",
    },
    "t-fake-load",
  );
  const write = finished(
    "Write",
    { file_path: "/fake/work/fake-load-2.txt", content: lines(2, "fake written") },
    "t-fake-load-2",
  );

  const first = render(<ToolCard item={edit} />);
  await settle();
  expect(loads.diff).toBe(0);

  fireEvent.click(toggle(false));
  const diff = await screen.findByRole("figure", { name: "Diff" });
  expect(loads.diff).toBe(1);
  expect(toggle(true)).toBeInTheDocument();
  expect(screen.getByText("+ fake new")).toBeInTheDocument();
  const output = screen.getByText("FAKE-RESULT-t-fake-load");
  expect(diff.compareDocumentPosition(output) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

  fireEvent.click(toggle(true));
  await settle();
  expect(screen.queryByRole("figure", { name: "Diff" })).toBeNull();
  fireEvent.click(toggle(false));
  expect(await screen.findByRole("figure", { name: "Diff" })).toBeInTheDocument();
  first.unmount();

  render(<ToolCard item={write} />);
  await settle();
  expect(screen.queryByRole("figure", { name: "Diff" })).toBeNull();
  fireEvent.click(toggle(false));
  expect(await screen.findByRole("figure", { name: "Diff" })).toBeInTheDocument();
  expect(loads.diff).toBe(1);
});
