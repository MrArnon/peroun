import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { drop, type EditorHandle, park } from "../../src/editor/dirty";
import type { EditorProps } from "../../src/editor/types";
import { VIEWS } from "../../src/viewer/kinds";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  fakeFile,
  flush,
  installViews,
  lastProps,
  seen,
  settle,
  stampOf,
  tabProps,
} from "../viewer-shell/helpers";

const editor = vi.hoisted(() => ({ seen: [] as unknown[], mounts: 0 }));
const header = vi.hoisted(() => ({ seen: [] as Record<string, unknown>[] }));

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/kinds", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  VIEWS: {},
}));
vi.mock("../../src/viewer/tokens/languages", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  languageFor: vi.fn((hint: string | null) => (hint === "ts" ? "typescript" : null)),
  languageName: vi.fn((language: string | null) =>
    language === "typescript" ? "TypeScript" : null,
  ),
}));
vi.mock("../../src/editor/EditorView", async () => {
  const { useEffect } = await import("react");
  function FakeEditor(props: unknown) {
    editor.seen.push(props);
    useEffect(() => {
      editor.mounts++;
    }, []);
    return <div data-testid="fake-editor">Fake editor</div>;
  }
  return { default: FakeEditor, EditorView: FakeEditor };
});
// Records the header's props and draws the real header.
vi.mock("../../src/viewer/header/Header", async (importOriginal) => {
  const actual = await importOriginal<Record<string, unknown>>();
  const out: Record<string, unknown> = { ...actual };
  for (const [name, value] of Object.entries(actual)) {
    const component = name === "default" || /^[A-Z]/.test(name);
    if (!component || typeof value !== "function") continue;
    const Real = value as ComponentType<Record<string, unknown>>;
    out[name] = (props: Record<string, unknown>) => {
      header.seen.push(props);
      return <Real {...props} />;
    };
  }
  return out;
});

const GONE = "The file was moved or deleted";
const DENIED = "Peroun cannot open this file here";
const stat = () => vi.mocked(viewerApi.viewerStat);

const lastEditor = (): EditorProps => {
  const last = editor.seen.at(-1);
  if (!last) throw new Error("the editor never rendered");
  return last as EditorProps;
};

const handle = (): EditorHandle => ({
  save: vi.fn(async () => true),
  discard: vi.fn(),
  blocked: () => null,
});

async function untilEditor() {
  for (let i = 0; i < 40 && editor.seen.length === 0; i++) await flush(50);
  await settle();
}

beforeEach(async () => {
  vi.useFakeTimers();
  installViews(VIEWS);
  editor.seen.length = 0;
  editor.mounts = 0;
  header.seen.length = 0;
  vi.mocked(api.viewerOpen).mockReset().mockResolvedValue(fakeFile());
  vi.mocked(api.viewerClose).mockReset().mockResolvedValue(undefined);
  stat().mockReset().mockResolvedValue(stampOf(fakeFile()));
  await import("../../src/editor/EditorView");
});

afterEach(() => {
  cleanup();
  drop("/r/src/beta.ts");
  vi.useRealTimers();
});

test("failed_open_with_parked_text_mounts_the_editor_gone", async () => {
  vi.mocked(api.viewerOpen).mockReset().mockRejectedValue(DENIED);
  park("/r/src/beta.ts", { text: "fake parked text" }, handle());
  render(<ViewerView {...tabProps({ mode: "edit" })} />);
  await settle();
  await untilEditor();
  expect(screen.getByTestId("fake-editor")).toBeInTheDocument();
  expect(lastEditor()).toMatchObject({ path: "/r/src/beta.ts", file: null, gone: true });
  expect(screen.queryByText(DENIED)).not.toBeInTheDocument();
  cleanup();

  drop("/r/src/beta.ts");
  editor.seen.length = 0;
  render(<ViewerView {...tabProps({ mode: "edit" })} />);
  await settle();
  await flush(500);
  await settle();
  expect(screen.getByText(DENIED)).toBeInTheDocument();
  expect(screen.queryByTestId("fake-editor")).not.toBeInTheDocument();
  expect(editor.seen).toHaveLength(0);
});

test("gone_keeps_the_editor_in_edit_mode", async () => {
  stat().mockResolvedValue(null);
  render(<ViewerView {...tabProps({ mode: "edit" })} />);
  await settle();
  await untilEditor();
  for (let i = 0; i < 40 && !lastEditor().gone; i++) await flush(250);
  await settle();
  expect(stat()).toHaveBeenCalled();
  expect(lastEditor().gone).toBe(true);
  expect(screen.getByTestId("fake-editor")).toBeInTheDocument();
  expect(screen.queryByText(GONE)).not.toBeInTheDocument();

  const opens = vi.mocked(api.viewerOpen).mock.calls.length;
  const mounts = editor.mounts;
  const bar = screen.getByRole("toolbar", { name: "beta.ts" });
  fireEvent.click(within(bar).getByRole("button", { name: "Reload" }));
  await settle();
  await flush(500);
  await settle();
  expect(vi.mocked(api.viewerOpen).mock.calls.length).toBe(opens);
  expect(editor.mounts).toBe(mounts);
  expect(screen.getByTestId("fake-editor")).toBeInTheDocument();
  expect(lastEditor().gone).toBe(true);
});

test("edit_starts_at_the_first_shown_line", async () => {
  const onMode = vi.fn();
  render(<ViewerView {...tabProps({ onMode })} />);
  await settle();
  const onTopLine = lastProps().onTopLine;
  expect(onTopLine).toBeTypeOf("function");
  act(() => onTopLine?.(40));
  await settle();

  const onEdit = header.seen
    .map((props) => props.onEdit)
    .filter((fn): fn is () => void => typeof fn === "function")
    .at(-1);
  expect(onEdit, "the header gets onEdit").toBeDefined();
  act(() => onEdit?.());
  expect(onMode).toHaveBeenCalledWith("edit", 40);
});

test("edit_mode_routes_text_kinds_to_the_editor", async () => {
  for (const kind of ["code", "markdown", "html"] as const) {
    editor.seen.length = 0;
    seen.length = 0;
    const file = fakeFile({ kind });
    vi.mocked(api.viewerOpen).mockResolvedValue(file);
    const openFile = vi.fn();
    render(<ViewerView {...tabProps({ mode: "edit", openFile })} />);
    await settle();
    await untilEditor();
    const props = lastEditor();
    expect(props, kind).toMatchObject({
      path: "/r/src/beta.ts",
      file,
      line: null,
      column: null,
      cwd: "/r",
      visible: true,
      agentBusy: false,
      gone: false,
      openFile,
    });
    expect(props.onMode, kind).toBeTypeOf("function");
    expect(props.reloadKey, kind).toBeTypeOf("number");
    expect(seen, `${kind} kind view`).toHaveLength(0);
    cleanup();
  }

  editor.seen.length = 0;
  seen.length = 0;
  vi.mocked(api.viewerOpen).mockResolvedValue(fakeFile({ kind: "table" }));
  render(<ViewerView {...tabProps({ mode: "edit" })} />);
  await settle();
  await flush(500);
  await settle();
  expect(screen.getByTestId("kind-view")).toBeInTheDocument();
  expect((lastProps() as unknown as { mode?: string }).mode).toBe("file");
  expect(editor.seen).toHaveLength(0);
});
