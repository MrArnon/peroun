import { cleanup, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { drop, type EditorHandle, park } from "../../src/editor/dirty";
import type { EditorProps } from "../../src/editor/types";
import { VIEWS } from "../../src/viewer/kinds";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import { fakeFile, flush, installViews, settle, stampOf, tabProps } from "../viewer-shell/helpers";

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

test("parked_text_shows_when_the_file_cannot_open_outside_edit_mode", async () => {
  vi.mocked(api.viewerOpen).mockReset().mockRejectedValue(DENIED);
  park("/r/src/beta.ts", { text: "fake parked text" }, handle());
  render(<ViewerView {...tabProps({ mode: "diff" })} />);
  await settle();
  await untilEditor();
  expect(screen.getByTestId("fake-editor")).toBeInTheDocument();
  expect(lastEditor()).toMatchObject({ path: "/r/src/beta.ts", file: null, gone: true });
  expect(screen.queryByText(DENIED)).not.toBeInTheDocument();
});

test("parked_text_shows_when_the_open_file_goes_outside_edit_mode", async () => {
  park("/r/src/beta.ts", { text: "fake parked text" }, handle());
  stat().mockReset().mockResolvedValue(null);
  render(<ViewerView {...tabProps({ mode: "file", visible: true })} />);
  await settle();
  await untilEditor();
  expect(screen.getByTestId("fake-editor")).toBeInTheDocument();
  expect(lastEditor()).toMatchObject({ path: "/r/src/beta.ts", gone: true });
  expect(screen.queryByText(GONE)).not.toBeInTheDocument();
});
