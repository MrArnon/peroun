import type { ModelOption } from "../agent-types";

export function rememberModels(_key: string, _rows: ModelOption[]): void {}

export function lastModels(_key: string): ModelOption[] | null {
  return null;
}
