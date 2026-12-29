// Only lazy views import these, so they stay out of the first chunk.
import { invoke } from "@tauri-apps/api/core";
import type { AgentDescription, AuthStatus, TerminalOpened } from "../agent-types";
import type { AgentInfo, Preview } from "../api";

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

export const agentsAuthStatus = (id: string, check?: boolean) =>
  invoke<AuthStatus>("agents_auth_status", { id, check });
export const agentsSignIn = (id: string, methodId: string) =>
  invoke<void>("agents_sign_in", { id, methodId });
export const agentsSignInTerminal = (id: string, methodId: string) =>
  invoke<TerminalOpened | null>("agents_sign_in_terminal", { id, methodId });
export const agentsSignOut = (id: string) =>
  invoke<{ supported: boolean; done: boolean }>("agents_sign_out", { id });
export const agentSignInTerminal = (key: string, methodId: string) =>
  invoke<TerminalOpened | null>("agent_sign_in_terminal", { key, methodId });
export const notifyHooksPreview = (on: boolean) => invoke<Preview>("notify_hooks_preview", { on });
export const notifyHooksApply = (previewId: string) =>
  invoke<void>("notify_hooks_apply", { previewId });
export const notifyHooksState = () =>
  invoke<{ on: boolean; others: boolean }>("notify_hooks_state");
export const notifyOthersSet = (on: boolean) => invoke<void>("notify_others_set", { on });
