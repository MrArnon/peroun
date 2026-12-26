// Only lazy views import these, so they stay out of the first chunk.
import { invoke } from "@tauri-apps/api/core";
import type { AgentDescription } from "../agent-types";
import type { AgentInfo } from "../api";

export const agentsPickProgram = (id: string) =>
  invoke<string | null>("agents_pick_program", { id });
export const agentsClearProgram = (id: string) => invoke<void>("agents_clear_program", { id });
export const agentsAddCustom = (name: string, args: string[]) =>
  invoke<AgentInfo | null>("agents_add_custom", { name, args });
export const agentsUpdateCustom = (id: string, name: string, args: string[]) =>
  invoke<AgentInfo | null>("agents_update_custom", { id, name, args });
export const agentsRemoveCustom = (id: string) => invoke<void>("agents_remove_custom", { id });
export const agentsForget = (id: string) => invoke<void>("agents_forget", { id });
export const agentsDescribe = (id: string) => invoke<AgentDescription>("agents_describe", { id });
