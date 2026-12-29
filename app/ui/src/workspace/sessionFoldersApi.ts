// The session list's folder states.
import { invoke } from "@tauri-apps/api/core";
import type { FolderState } from "../api";

export const SESSION_FOLDERS_MAX = 2_000;
export const HIDDEN_SESSIONS_MAX = 5_000;

export const sessionFoldersState = () =>
  invoke<Record<string, FolderState>>("session_folders_state");
