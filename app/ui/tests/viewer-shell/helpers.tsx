import { act } from "@testing-library/react";
import { type ComponentType, lazy } from "react";
import { vi } from "vitest";
import type { FileStamp, ViewerFile } from "../../src/api";
import type { KindViewProps, ViewerTabProps } from "../../src/viewer/types";

export const KINDS = [
  "code",
  "markdown",
  "html",
  "image",
  "pdf",
  "table",
  "notebook",
  "docx",
  "pptx",
] as const;

export const seen: KindViewProps[] = [];
export const viewState = { throwing: false };

export function FakeKindView(props: KindViewProps) {
  seen.push(props);
  if (viewState.throwing) throw new Error("fake view failure");
  return <div data-testid="kind-view">{`${props.file.kind} reload ${props.reloadKey}`}</div>;
}

export const lastProps = (): KindViewProps => {
  const last = seen.at(-1);
  if (!last) throw new Error("the kind view never rendered");
  return last;
};

type Views = Record<string, unknown>;
type Loaded = { default: ComponentType<KindViewProps> };

export function installViews(views: unknown) {
  const target = views as Views;
  for (const kind of KINDS) {
    target[kind] = lazy(() => Promise.resolve<Loaded>({ default: FakeKindView }));
  }
  seen.length = 0;
  viewState.throwing = false;
}

export function holdView(views: unknown, kind: (typeof KINDS)[number]): () => void {
  let release: () => void = () => {};
  (views as Views)[kind] = lazy(
    () =>
      new Promise<Loaded>((resolve) => {
        release = () => resolve({ default: FakeKindView });
      }),
  );
  return () => release();
}

export const fakeFile = (over: Partial<ViewerFile> = {}): ViewerFile => ({
  id: "v-fake-1",
  path: "/r/src/beta.ts",
  name: "beta.ts",
  kind: "code",
  bytes: 12_300,
  modifiedMs: 1_700_000_000_000,
  mediaType: null,
  language: "ts",
  tooLarge: false,
  repo: null,
  relative: "src/beta.ts",
  quickLook: true,
  ...over,
});

export const stampOf = (file: ViewerFile): FileStamp => ({
  bytes: file.bytes,
  modifiedMs: file.modifiedMs,
});

export const tabProps = (over: Partial<ViewerTabProps> = {}): ViewerTabProps => ({
  path: "/r/src/beta.ts",
  line: null,
  mode: "file",
  cwd: "/r",
  visible: true,
  epoch: 0,
  openFile: vi.fn(),
  ...over,
});

export async function flush(ms = 0) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

export async function settle() {
  for (let i = 0; i < 6; i++) await flush(0);
}
