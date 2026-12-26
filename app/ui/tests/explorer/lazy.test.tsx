// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { cleanup, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ExplorerProps } from "../../src/explorer/ExplorerSlot";
import { clearDirty, file, findItem, props, resetMocks, serve } from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
});

test("explorer_is_lazy", async () => {
  const source: string = readFileSync(
    new URL(import.meta.url.replace(/tests\/explorer\/[^/]+$/, "src/explorer/ExplorerSlot.tsx")),
    "utf8",
  );
  expect(source).toMatch(/import\(\s*["']\.\/ExplorerPanel(?:\.tsx)?["']\s*\)/);
  expect(source).not.toMatch(
    /(?:^|\n)\s*(?:import(?!\s+type\b)|export)\b[^;]*?from\s*["']\.\/ExplorerPanel(?:\.tsx?)?["']/,
  );

  serve({ "": [file("README.md")] });
  const slot = (await import("../../src/explorer/ExplorerSlot")) as unknown as {
    ExplorerSlot?: ComponentType<ExplorerProps>;
    default?: ComponentType<ExplorerProps>;
  };
  const Slot = (slot.ExplorerSlot ?? slot.default) as ComponentType<ExplorerProps>;
  render(<Slot {...props()} />);
  expect(await findItem("README.md")).toBeInTheDocument();
  expect(screen.getByRole("tree")).toBeInTheDocument();
});
