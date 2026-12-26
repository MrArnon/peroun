import { type ComponentType, type LazyExoticComponent, lazy } from "react";
import type { ViewKind } from "../api";
import type { KindViewProps } from "./types";

type View = LazyExoticComponent<ComponentType<KindViewProps>>;

export const VIEWS: Record<Exclude<ViewKind, "other">, View> = {
  code: lazy(() => import("./code/CodeView")),
  table: lazy(() => import("./table/TableView")),
  image: lazy(() => import("./image/ImageView")),
  pdf: lazy(() => import("./pdf/PdfView")),
  markdown: lazy(() => import("./markdown/MarkdownView")),
  html: lazy(() => import("./html/HtmlView")),
  notebook: lazy(() => import("./notebook/NotebookView")),
  docx: lazy(() => import("./office/DocxView")),
  pptx: lazy(() => import("./office/PptxView")),
};

export { EDITABLE, EDITOR } from "./editing";
