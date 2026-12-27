import { cleanup, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { preview } from "../config-forms/fixtures";
import { findReviewDialog, renderDiff } from "../config-forms/helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());

afterEach(cleanup);

test("the review's diff is a region named after the file", async () => {
  await renderDiff({ preview: preview({ label: "settings.local.json" }) });
  const dialog = await findReviewDialog();
  const region = within(dialog).getByRole("region", { name: "Changes to settings.local.json" });
  await waitFor(() => expect(region.textContent).toContain("fake-model-b"));
});
