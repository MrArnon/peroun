import { screen } from "@testing-library/react";
import type { ViewerFile } from "../../src/api";
import type { KindViewProps } from "../../src/viewer/types";

export function fakeFile(over: Partial<ViewerFile> = {}): ViewerFile {
  return {
    id: "f-1",
    path: "/fake/root/notes.md",
    name: "notes.md",
    kind: "markdown",
    bytes: 100,
    modifiedMs: 1,
    mediaType: null,
    language: "md",
    tooLarge: false,
    repo: null,
    relative: "notes.md",
    quickLook: false,
    ...over,
  };
}

export function viewProps(file: ViewerFile, over: Partial<KindViewProps> = {}): KindViewProps {
  return {
    file,
    line: null,
    mode: "file",
    cwd: null,
    visible: true,
    reloadKey: 0,
    openFile: () => {},
    ...over,
  };
}

export const text = (body: string) => ({ text: body, encoding: "utf-8" as const, crlf: false });

export function sourceToggle(): HTMLElement {
  return (
    screen.queryByRole("button", { name: "Source" }) ??
    screen.queryByRole("switch", { name: "Source" }) ??
    screen.getByRole("checkbox", { name: "Source" })
  );
}
