import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import App from "../src/App";

test("renders_app_title", () => {
  render(<App />);
  expect(screen.getByRole("heading", { name: "Simargl" })).toBeInTheDocument();
});
