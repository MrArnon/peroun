import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { drop, type EditorHandle, park, setDirty } from "../../src/editor/dirty";
import { VIEWS } from "../../src/viewer/kinds";
import { STAMP_EVERY_MS } from "../../src/viewer/useStamp";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import { fakeFile, flush, installViews, settle, stampOf, tabProps } from "../viewer-shell/helpers";

const log = vi.hoisted(() => ({ mounts: 0 }));

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/kinds", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  VIEWS: {},
}));
// As the editor does: takes the parked text on mount and parks it again on unmount while dirty.
vi.mock("../../src/editor/EditorView", async () => {
  const { useEffect } = await import("react");
  const d = await import("../../src/editor/dirty");
  function FakeEditor(props: { path: string }) {
    useEffect(() => {
      log.mounts++;
      const taken = d.unpark(props.path);
      return () => {
        if (d.isDirty(props.path))
          d.park(props.path, taken ?? { text: "fake edited text" }, {
            save: async () => false,
            discard: () => {},
            blocked: () => null,
          });
      };
    }, [props.path]);
    return <div data-testid="fake-editor">Fake editor</div>;
  }
  return { default: FakeEditor, EditorView: FakeEditor };
});

const PATH = "/r/src/beta.ts";
const DENIED = "Peroun cannot open this file here";
const shown = () => screen.queryByTestId("fake-editor") !== null;
const stat = () => vi.mocked(viewerApi.viewerStat);

const handle = (): EditorHandle => ({
  save: vi.fn(async () => true),
  discard: vi.fn(),
  blocked: () => null,
});

const parkDirty = () => {
  park(PATH, { text: "fake parked text" }, handle());
  setDirty(PATH, true);
};

async function untilEditor() {
  for (let i = 0; i < 40 && !shown(); i++) await flush(50);
  await settle();
}

beforeEach(async () => {
  vi.useFakeTimers();
  installViews(VIEWS);
  log.mounts = 0;
  vi.mocked(api.viewerOpen).mockReset().mockResolvedValue(fakeFile());
  vi.mocked(api.viewerClose).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.editorDirty).mockReset().mockResolvedValue(undefined);
  stat().mockReset().mockResolvedValue(stampOf(fakeFile()));
  await import("../../src/editor/EditorView");
});

afterEach(() => {
  cleanup();
  drop(PATH);
  vi.useRealTimers();
});

test("parked_text_stays_shown_across_renders_when_the_file_cannot_open", async () => {
  vi.mocked(api.viewerOpen).mockReset().mockRejectedValue(DENIED);
  parkDirty();
  const r = render(<ViewerView {...tabProps({ mode: "diff" })} />);
  await settle();
  await untilEditor();
  for (let i = 0; i < 4; i++) {
    r.rerender(<ViewerView {...tabProps({ mode: "diff", agentBusy: i % 2 === 0 })} />);
    await settle();
    expect(shown()).toBe(true);
  }
  expect(log.mounts).toBe(1);
  expect(screen.queryByText(DENIED)).not.toBeInTheDocument();
});

test("parked_text_of_a_gone_file_stays_shown_across_renders", async () => {
  parkDirty();
  stat().mockReset().mockResolvedValue(null);
  const r = render(<ViewerView {...tabProps({ mode: "file" })} />);
  await settle();
  await untilEditor();
  for (let i = 0; i < 4; i++) {
    r.rerender(<ViewerView {...tabProps({ mode: "file", agentBusy: i % 2 === 0 })} />);
    await settle();
    expect(shown()).toBe(true);
  }
  expect(log.mounts).toBe(1);
});

test("text_parked_on_leaving_edit_mode_shows_once_the_file_goes", async () => {
  const r = render(<ViewerView {...tabProps({ mode: "edit" })} />);
  await settle();
  await untilEditor();
  act(() => setDirty(PATH, true));
  r.rerender(<ViewerView {...tabProps({ mode: "diff" })} />);
  await settle();
  expect(shown()).toBe(false);
  stat().mockReset().mockResolvedValue(null);
  await flush(STAMP_EVERY_MS + 10);
  await settle();
  await untilEditor();
  for (let i = 0; i < 3; i++) {
    r.rerender(<ViewerView {...tabProps({ mode: "diff", agentBusy: i % 2 === 0 })} />);
    await settle();
    expect(shown()).toBe(true);
  }
  expect(log.mounts).toBe(2);
});

test("dropped_text_gives_way_to_the_error_line", async () => {
  vi.mocked(api.viewerOpen).mockReset().mockRejectedValue(DENIED);
  parkDirty();
  render(<ViewerView {...tabProps({ mode: "diff" })} />);
  await settle();
  await untilEditor();
  act(() => drop(PATH));
  await settle();
  expect(shown()).toBe(false);
  expect(screen.getByText(DENIED)).toBeInTheDocument();
});
