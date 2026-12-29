// The Changes view's source control steps; only lazy code imports these.
import { invoke } from "@tauri-apps/api/core";
import type { BranchList, GitStep, RepoState } from "../api";

export const COMMIT_MESSAGE_MAX = 65_536;
export const STEP_NOTE_MS = 2_000;
export const STEP_STATUS_MS = 8_000;

export const gitStage = (cwd: string, paths: string[]) =>
  invoke<GitStep>("git_stage", { cwd, paths });
export const gitUnstage = (cwd: string, paths: string[]) =>
  invoke<GitStep>("git_unstage", { cwd, paths });
export const gitDiscard = (cwd: string, paths: string[]) =>
  invoke<GitStep>("git_discard", { cwd, paths });
export const gitStageHunk = (cwd: string, path: string, index: number, hunkId: string) =>
  invoke<GitStep>("git_stage_hunk", { cwd, path, index, hunkId });
export const gitUnstageHunk = (cwd: string, path: string, index: number, hunkId: string) =>
  invoke<GitStep>("git_unstage_hunk", { cwd, path, index, hunkId });
export const gitDiscardHunk = (cwd: string, path: string, index: number, hunkId: string) =>
  invoke<GitStep>("git_discard_hunk", { cwd, path, index, hunkId });
export const gitRepoState = (cwd: string) => invoke<RepoState>("git_repo_state", { cwd });
export const gitCommit = (cwd: string, message: string, amend: boolean, stepId: string) =>
  invoke<GitStep>("git_commit", { cwd, message, amend, stepId });
export const gitBranches = (cwd: string) => invoke<BranchList>("git_branches", { cwd });
export const gitSwitch = (cwd: string, name: string, stepId: string) =>
  invoke<GitStep>("git_switch", { cwd, name, stepId });
export const gitCreateBranch = (cwd: string, name: string, stepId: string) =>
  invoke<GitStep>("git_create_branch", { cwd, name, stepId });
export const gitPush = (cwd: string, remote: string | null, stepId: string) =>
  invoke<GitStep>("git_push", { cwd, remote, stepId });
export const gitPull = (cwd: string, stepId: string) =>
  invoke<GitStep>("git_pull", { cwd, stepId });
export const gitFetch = (cwd: string, stepId: string) =>
  invoke<GitStep>("git_fetch", { cwd, stepId });
export const gitStepCancel = (stepId: string) => invoke<void>("git_step_cancel", { stepId });
