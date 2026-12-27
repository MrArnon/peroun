import { act, render, screen, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import type { FileDiff, Preview, ViewerFile } from "../../src/api";
import * as api from "../../src/api";
import type { ViewerTabProps } from "../../src/viewer/types";
import ViewerView from "../../src/viewer/ViewerView";
import { docText, fakeFile } from "../editor/support";
import { awaitLibrary, stubLayout } from "../helpers/editor";
import { tabProps } from "../viewer-shell/helpers";

export const CONFIG_PATH = "/fake/config/agents/reviewer.md";
export const PLAIN_PATH = "/fake/project/src/alpha.md";
export const MANAGED_LINE = "Managed settings are read-only";
export const LINKS_OUT_LINE = "This file links outside the agent's folders; edit it where it lives";

export const configFile = (): ViewerFile =>
  fakeFile({
    id: "fake-config-view-1",
    path: CONFIG_PATH,
    name: "reviewer.md",
    language: null,
    relative: null,
  });

export const plainFile = (): ViewerFile =>
  fakeFile({
    id: "fake-plain-view-1",
    path: PLAIN_PATH,
    name: "alpha.md",
    language: null,
    relative: "src/alpha.md",
  });

const emptyDiff = (): FileDiff => ({
  path: "agents/reviewer.md",
  status: "modified",
  binary: false,
  tooLarge: false,
  hunks: [],
});

export const preview = (over: Partial<Preview> = {}): Preview => ({
  previewId: null,
  label: "reviewer.md",
  path: CONFIG_PATH,
  diff: emptyDiff(),
  problems: [],
  warnings: [],
  commands: [],
  reach: { sessions: 0, restart: 0, categories: [] },
  ...over,
});

// The tab's flag as P8-T02 carries it from `OpenFileOptions.config`.
export const viewerTab = (file: ViewerFile, config: boolean): ViewerTabProps =>
  ({
    ...tabProps({ path: file.path, mode: "edit", cwd: "/fake/project" }),
    ...(config ? { config: true } : {}),
  }) as ViewerTabProps;

export async function mountTab(file: ViewerFile, config: boolean, until: string) {
  stubLayout();
  vi.mocked(api.viewerOpen).mockReset().mockResolvedValue(file);
  const view = render(<ViewerView {...viewerTab(file, config)} />);
  await act(async () => {
    await awaitLibrary();
  });
  await waitFor(() => expect(document.querySelector(".cm-editor")).not.toBeNull(), {
    timeout: 5000,
  });
  await waitFor(() => expect(docText()).toBe(until));
  return view;
}

export const reviewDialog = () => screen.findByRole("dialog", {}, { timeout: 5000 });

export const isDisabled = (el: HTMLElement) =>
  el.hasAttribute("disabled") || el.getAttribute("aria-disabled") === "true";

export const buttonIn = (box: HTMLElement, name: string) =>
  within(box).getByRole("button", { name });
