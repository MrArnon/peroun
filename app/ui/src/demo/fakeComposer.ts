import { emit } from "@tauri-apps/api/event";
import type { AgentEvent, Attachment } from "../agent-types";
import type { ChangeList, FileDiff, FileMatches, LiveSession, RewindAnswer } from "../api";

/** Answers to the message box, message action, changes and terminal commands. */
export type ComposerFake = {
  /** One answer per press of Attach files; a string is the core's refusal. */
  picks?: (Attachment[] | string)[];
  files?: FileMatches;
  changes?: ChangeList;
  diffs?: Record<string, FileDiff>;
  /** By message id; the rewound ones also get the core's notice. */
  rewinds?: Record<string, RewindAnswer>;
  /** The fork's session and the events its agent sends once it starts. */
  fork?: { session: LiveSession; events: AgentEvent[] };
  /** Sent back as one reply and a turn end for every prompt. */
  reply?: string;
  /** The agent has not answered yet: a pick is queued until it does. */
  queued?: boolean;
};

type Args = Record<string, unknown> | undefined;
type Send = (key: string, event: AgentEvent) => void;

const NOT_HANDLED = Symbol("not handled");

const SHELL = "demo-shell-1";
const SHELL_TEXT =
  "you@demo granite % ls\r\nREADME.md  package.json  src  tests\r\nyou@demo granite % git status --short\r\n M src/build.ts\r\nyou@demo granite % ";
let shellShown = false;

const files = (n: number) => (n === 1 ? "1 file" : `${n} files`);

function rewoundNotice(a: RewindAnswer): string {
  if (a.outcome !== "rewound") return "";
  const left =
    a.skipped === 1
      ? " 1 file was left as it is."
      : a.skipped > 1
        ? ` ${a.skipped} files were left as they are.`
        : "";
  return `Files rewound: ${files(a.filesChanged.length)}${left}`;
}

export function composerCommand(
  cmd: string,
  args: Args,
  fake: ComposerFake,
  live: LiveSession[],
  send: Send,
): unknown {
  const key = String(args?.key);
  switch (cmd) {
    case "attachment_pick": {
      const next = fake.picks?.shift() ?? [];
      if (typeof next === "string") throw new Error(next);
      return next;
    }
    case "attachment_add_paths":
      return [];
    case "attachment_add_image":
      throw new Error("PNG, JPEG, GIF or WebP only.");
    case "attachment_remove":
    case "agent_interrupt":
    case "agent_stop_task":
    case "open_path":
    case "pty_write":
      return null;
    case "pty_resize":
      // The core holds a shell's first output until the terminal reports its size.
      if (!shellShown && args?.id === SHELL) {
        shellShown = true;
        emit("pty-data", { id: SHELL, dataBase64: btoa(SHELL_TEXT) }).catch(() => {});
      }
      return null;
    case "agent_background_tasks":
      return true;
    case "agent_prompt":
      if (fake.reply) {
        send(key, {
          kind: "assistantMessage",
          messageId: `${key}-reply`,
          blocks: [{ type: "text", text: fake.reply }],
        });
        send(key, { kind: "turnEnd", isError: false, durationMs: 1200 });
      }
      return null;
    case "agent_set_mode":
      send(
        key,
        fake.queued
          ? { kind: "optionsQueued", mode: String(args?.mode) }
          : { kind: "modeChanged", mode: String(args?.mode) },
      );
      return null;
    case "agent_set_model":
    case "agent_set_effort":
      if (fake.queued) {
        const k = cmd === "agent_set_model" ? "model" : "effort";
        send(key, {
          kind: "optionsQueued",
          [k]: String(args?.[k === "model" ? "model" : "level"]),
        });
      }
      return null;
    case "workspace_files": {
      const found = fake.files ?? { files: [], truncated: false, repo: true };
      const query = String(args?.query).toLowerCase();
      return { ...found, files: found.files.filter((f) => f.path.toLowerCase().includes(query)) };
    }
    case "git_changes":
      return fake.changes ?? { repo: true, files: [], ignored: [], truncated: false };
    case "git_file_diff": {
      const path = String(args?.path);
      return (
        fake.diffs?.[path] ?? {
          path,
          status: "modified",
          binary: false,
          tooLarge: false,
          hunks: [],
        }
      );
    }
    case "pty_open_shell":
      shellShown = false;
      return SHELL;
    case "agent_rewind_files": {
      const answer = fake.rewinds?.[String(args?.uuid)] ?? { outcome: "cancelled" };
      if (answer.outcome === "rewound") send(key, { kind: "notice", text: rewoundNotice(answer) });
      return answer;
    }
    case "agent_fork": {
      if (!fake.fork) return { outcome: "unavailable", reason: "Restart the session first" };
      const { session } = fake.fork;
      live.push(session);
      for (const event of fake.fork.events) send(session.key, event);
      return { outcome: "forked", session, rewound: null };
    }
    default:
      return NOT_HANDLED;
  }
}

export const notHandled = (answer: unknown) => answer === NOT_HANDLED;
