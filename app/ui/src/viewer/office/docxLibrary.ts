import type { Options } from "docx-preview";

export const DOCX_OPTIONS: Readonly<Record<string, unknown>> = Object.freeze({
  className: "docx",
  inWrapper: true,
  ignoreWidth: false,
  ignoreHeight: false,
  ignoreFonts: true,
  breakPages: true,
  ignoreLastRenderedPageBreak: true,
  experimental: false,
  trimXmlDeclaration: true,
  // data: URLs, because the library never revokes the blob: URLs it would make.
  useBase64URL: true,
  renderHeaders: true,
  renderFooters: true,
  renderFootnotes: true,
  renderEndnotes: true,
  renderComments: false,
  renderChanges: false,
  // Otherwise an embedded HTML part becomes an unsandboxed frame in the app's origin.
  renderAltChunks: false,
  debug: false,
});

export async function renderDocx(
  bytes: ArrayBuffer,
  body: HTMLElement,
  styles: HTMLElement,
): Promise<void> {
  const { renderAsync } = await import("docx-preview");
  const blob = new Blob([bytes]);
  await renderAsync(blob, body, styles, { ...DOCX_OPTIONS } as Partial<Options>);
}
