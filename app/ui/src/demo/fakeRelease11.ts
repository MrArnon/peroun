import { emit } from "@tauri-apps/api/event";
import type { BranchList, FolderState, GitStep, RepoState, StatusEntry } from "../api";
import type { EditorFake } from "./fakeEditor";
import { makeRelease11ExtraCommand, type Release11ExtraFake } from "./fakeRelease11Extra";
import { makeRelease111Command, type Release111Fake } from "./fakeRelease111";

/** The 1.1 release's commands: source control steps, file actions, terminals and folders. */
export type Release11Fake = {
  repo?: RepoState;
  branches?: BranchList;
  /** What a commit answers; a done step otherwise. */
  commit?: GitStep;
  /** Fetch, pull and push wait until Stop, so their running line shows. */
  slowSync?: boolean;
  /** The shell a terminal opens, its first output, and whether it echoes what it is sent. */
  shell?: { id: string; text: string; echo: boolean };
  folders?: Record<string, FolderState>;
} & Release11ExtraFake &
  Release111Fake;

type Args = Record<string, unknown>;

const NOT_HANDLED = Symbol("not handled");
export const release11NotHandled = (answer: unknown) => answer === NOT_HANDLED;

const done = (summary: string | null = null): GitStep => ({ kind: "done", summary, output: "" });
const b64 = (text: string) => btoa(String.fromCharCode(...new TextEncoder().encode(text)));
const unb64 = (data: string) =>
  new TextDecoder().decode(Uint8Array.from(atob(data), (c) => c.charCodeAt(0)));

function moveEntries(editor: EditorFake | undefined, paths: string[], stage: boolean) {
  const entries = editor?.status.entries;
  if (!entries) return;
  for (const e of entries) {
    if (!paths.includes(e.path)) continue;
    if (stage) {
      e.staged = e.untracked ? "added" : (e.unstaged ?? e.staged);
      e.unstaged = null;
      e.untracked = false;
    } else {
      e.unstaged = e.staged === "added" ? null : e.staged;
      e.untracked = e.staged === "added";
      e.staged = null;
    }
  }
}

function dropEntries(editor: EditorFake | undefined, paths: string[]) {
  const status = editor?.status;
  if (status) status.entries = status.entries.filter((e: StatusEntry) => !paths.includes(e.path));
}

const parentOf = (rel: string) => rel.replace(/\/$/, "").split("/").slice(0, -1).join("/");

/** Answers the 1.1 commands from `fake`; `editor` holds the tree and the status they change. */
export function makeRelease11Command(fake: Release11Fake, editor?: EditorFake) {
  const waiting = new Map<string, (step: GitStep) => void>();
  const extra = makeRelease11ExtraCommand(fake, NOT_HANDLED);
  const p111 = makeRelease111Command(fake, fake.account, NOT_HANDLED);
  let shellOpen = false;
  let shellShown = false;
  const wait = (id: string) =>
    fake.slowSync
      ? new Promise<GitStep>((resolve) => waiting.set(id, resolve))
      : Promise.resolve(done());

  const sendShell = (text: string) => {
    if (!fake.shell) return;
    emit("pty-data", { id: fake.shell.id, dataBase64: b64(text) }).catch(() => {});
  };

  return (cmd: string, args: Args = {}): unknown => {
    const own = p111(cmd, args);
    if (own !== NOT_HANDLED) return own;
    switch (cmd) {
      case "git_repo_state":
        return fake.repo ?? NOT_HANDLED;
      case "git_branches":
        return fake.branches ?? { branches: [], truncated: false };
      case "git_stage":
        moveEntries(editor, args.paths as string[], true);
        return done();
      case "git_unstage":
        moveEntries(editor, args.paths as string[], false);
        return done();
      case "git_discard":
        dropEntries(editor, args.paths as string[]);
        return done();
      case "git_stage_hunk":
        moveEntries(editor, [String(args.path)], true);
        return done();
      case "git_unstage_hunk":
        moveEntries(editor, [String(args.path)], false);
        return done();
      case "git_discard_hunk":
        dropEntries(editor, [String(args.path)]);
        return done();
      case "git_commit":
        return fake.commit ?? done("Committed 1 file");
      case "git_switch":
      case "git_create_branch": {
        const given = String(args.name);
        const list = fake.branches?.branches ?? [];
        const remote = cmd === "git_switch" && list.some((b) => b.name === given && b.remote);
        // A remote branch becomes a local one of its own name.
        const name = remote ? given.replace(/^[^/]*\//, "") : given;
        if (fake.repo) fake.repo = { ...fake.repo, branch: name, ahead: 0, behind: 0 };
        const local = list.filter((b) => !b.remote);
        const others = list.filter((b) => b.remote);
        const kept = local.map((b) => ({ ...b, current: b.name === name }));
        if (!kept.some((b) => b.name === name))
          kept.push({ name, current: true, upstream: remote ? given : null, remote: false });
        fake.branches = {
          truncated: fake.branches?.truncated ?? false,
          branches: [...kept, ...others],
        };
        return done(null);
      }
      case "git_fetch":
      case "git_pull":
      case "git_push":
        return wait(String(args.stepId));
      case "git_step_cancel": {
        const id = String(args.stepId);
        waiting.get(id)?.({ kind: "cancelled" });
        waiting.delete(id);
        return null;
      }
      case "files_create": {
        const parent = String(args.rel ?? "");
        const rel = parent ? `${parent}/${args.name}` : String(args.name);
        const kind = args.kind === "folder" ? "folder" : "file";
        editor?.tree.push(kind === "folder" ? `${rel}/` : rel);
        return { kind: "done", from: null, to: `${editor?.viewer.root}/${rel}` };
      }
      case "files_rename": {
        const from = String(args.from);
        const to = String(args.to);
        if (editor)
          editor.tree = editor.tree.map((p) =>
            p === from || p.startsWith(`${from}/`) ? to + p.slice(from.length) : p,
          );
        const root = editor?.viewer.root;
        return { kind: "done", from: `${root}/${from}`, to: `${root}/${to}` };
      }
      case "files_delete": {
        const rel = String(args.rel);
        if (editor) editor.tree = editor.tree.filter((p) => p !== rel && !p.startsWith(`${rel}/`));
        return { kind: "done", from: null, to: `${editor?.viewer.root}/${parentOf(rel)}` };
      }
      case "session_folders_state":
        return fake.folders ?? NOT_HANDLED;
      case "pty_list":
        return fake.shell && shellOpen
          ? [{ id: fake.shell.id, sessionId: "", exited: null, quoting: "posix" }]
          : NOT_HANDLED;
      case "pty_open_shell":
        if (!fake.shell) return NOT_HANDLED;
        shellOpen = true;
        shellShown = false;
        return fake.shell.id;
      case "pty_resize":
        // The core holds a shell's first output until the terminal reports its size.
        if (!fake.shell || args.id !== fake.shell.id) return NOT_HANDLED;
        if (!shellShown) {
          shellShown = true;
          sendShell(fake.shell.text);
        }
        return null;
      case "pty_write":
        if (!fake.shell || args.id !== fake.shell.id) return NOT_HANDLED;
        if (fake.shell.echo) sendShell(unb64(String(args.dataBase64 ?? "")));
        return null;
      default:
        return extra(cmd, args);
    }
  };
}
