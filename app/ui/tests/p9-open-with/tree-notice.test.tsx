import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { dir, file, findItem, mount, resetMocks, serve } from "../explorer/helpers";
import { OPEN_WITH, onPlatform, openMenu } from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

const REFUSED = "Fake refusal: not a file to open with an app";

beforeEach(() => {
  resetMocks();
  onPlatform("mac");
  serve({ "": [dir("src"), file("run.sh")] });
  vi.mocked(api.viewerOpen).mockImplementation((path: string) =>
    Promise.resolve({
      id: "v-fake-8",
      path,
      name: "run.sh",
      kind: "code",
      bytes: 12,
      modifiedMs: 1000,
      mediaType: null,
      language: null,
      tooLarge: false,
      repo: null,
      relative: null,
      quickLook: false,
    }),
  );
  vi.mocked(api.openWithPick).mockRejectedValue(new Error(REFUSED));
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  document.body.replaceChildren();
});

test("a failing pick from the tree shows its message", async () => {
  mount();
  fireEvent.contextMenu(await findItem("run.sh"));
  const menu = await openMenu();
  fireEvent.click(within(menu).getByRole("menuitem", { name: OPEN_WITH }));
  await waitFor(() => expect(api.viewerClose).toHaveBeenCalledWith("v-fake-8"));
  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent(REFUSED);
});
