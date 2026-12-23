import "@testing-library/jest-dom/vitest";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { HIDDEN_KEY, useGroupList } from "../../src/groupPrefs";

function Probe() {
  const { list, add } = useGroupList(HIDDEN_KEY);
  return (
    <button type="button" onClick={() => add("x")}>
      {list.join(",") || "none"}
    </button>
  );
}

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test.each(["{not json", '{"a":1}', '"str"'])("bad stored value %s counts as empty", (raw) => {
  localStorage.setItem(HIDDEN_KEY, raw);
  render(<Probe />);
  expect(screen.getByRole("button")).toHaveTextContent("none");
});

test("a storage event updates subscribers", () => {
  render(<Probe />);
  act(() => {
    localStorage.setItem(HIDDEN_KEY, JSON.stringify(["a", 3, "b"]));
    window.dispatchEvent(new StorageEvent("storage", { key: HIDDEN_KEY }));
  });
  expect(screen.getByRole("button")).toHaveTextContent("a,b");
});
