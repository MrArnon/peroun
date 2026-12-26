import { type ComponentType, type LazyExoticComponent, lazy } from "react";
import type { ViewKind } from "../api";
import type { EditorProps } from "../editor/types";

export const EDITABLE: ReadonlySet<ViewKind> = new Set<ViewKind>(["code", "markdown", "html"]);

export const EDITOR: LazyExoticComponent<ComponentType<EditorProps>> = lazy(
  () => import("../editor/EditorView"),
);
