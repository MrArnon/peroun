import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";
import { installMatchMedia, resetEnvironment } from "./harness";

beforeEach(resetEnvironment);

test("theme_select_lists_three_options_and_changes_choice", async () => {
  installMatchMedia(false);
  const theme = await import("../../src/theme");
  const { ThemeSelect } = await import("../../src/ThemeSelect");
  theme.initTheme();
  render(<ThemeSelect />);

  const select = screen.getByRole("combobox", { name: "Theme" }) as HTMLSelectElement;
  const options = Array.from(select.options).map((o) => [o.textContent, o.value]);
  expect(options).toEqual([
    ["System", "system"],
    ["Light", "light"],
    ["Dark", "dark"],
  ]);
  expect(select.value).toBe("system");

  fireEvent.change(select, { target: { value: "dark" } });
  expect(theme.getThemeChoice()).toBe("dark");
  expect(localStorage.getItem("peroun.theme")).toBe("dark");
  expect(document.documentElement.dataset.theme).toBe("dark");
  expect(select.value).toBe("dark");

  fireEvent.change(select, { target: { value: "system" } });
  expect(theme.getThemeChoice()).toBe("system");
});
