import type { LiveSession } from "../api";
import type { Preview } from "../config/types";
import type { DemoItem } from "./configData";
import { type ConfigFake, NOT_HERE, parse, textOf } from "./fakeConfig";
import type { Pending } from "./fakeConfigCore";

type Args = Record<string, unknown>;
type Core = {
  item(id: string): DemoItem;
  preview(
    of: DemoItem,
    after: string,
    categories: string[],
    commands?: string[],
    extra?: Omit<Pending, "itemId" | "after">,
  ): Preview;
};

const BACKUPS_LEFT = "2 backups of this file still hold the key; delete them from Backups";
const keyWarning = (profile: string) =>
  `Sessions that use your own settings no longer get this key; start them with the profile \`${profile}\` instead.`;
const KIND_WORDS: Record<string, string> = { agent: "agents", command: "commands" };

/** The follow-up's commands: plugin items, other agents, deleted files, session samples, key moves. */
export function makeExtraCommand(fake: ConfigFake, live: () => LiveSession[], core: Core) {
  const hookFolder = (hookId: string) => core.item(hookId.split("/")[0] ?? "").folder;
  const reached = (hookId: string) => {
    const folder = hookFolder(hookId);
    return live().filter((s) => s.state !== "closed" && (folder === null || s.cwd === folder));
  };

  const restore = (deletedId: string, backupId: string) => {
    const gone = fake.deleted?.find((d) => d.id === deletedId);
    const text = gone?.texts[backupId];
    if (!gone || text === undefined) throw "The backup was moved or deleted";
    const back: DemoItem = {
      id: `demo-cfg-${deletedId}`,
      level: gone.level,
      kind: gone.kind,
      name: gone.path.slice(gone.path.lastIndexOf("/") + 1),
      path: gone.path,
      folder: gone.folder,
      text: "",
    };
    const categories = [KIND_WORDS[gone.kind] ?? "other settings"];
    return core.preview(back, text, categories, [], { add: back, deletedId });
  };

  const moveKey = (itemId: string, name: string, profile: string) => {
    const of = core.item(itemId);
    const value = parse(of.text);
    const env = (value.env ?? {}) as Record<string, unknown>;
    if (!(name in env)) throw "This file does not set the key";
    delete env[name];
    if (Object.keys(env).length === 0) delete value.env;
    const p = core.preview(of, textOf(value), ["environment"], [], { warning: BACKUPS_LEFT });
    return { ...p, warnings: [...p.warnings, keyWarning(profile)] };
  };

  return async (cmd: string, args: Args): Promise<unknown> => {
    switch (cmd) {
      case "config_plugin_items":
        return fake.plugins;
      case "config_other_agents":
        return fake.others;
      case "config_other_text": {
        const text = fake.otherTexts[String(args.itemId)];
        if (!text) throw "This file is not text";
        return text;
      }
      case "config_deleted":
        return (fake.deleted ?? []).map(({ texts: _t, folder: _f, ...d }) => d);
      case "config_restore_deleted":
        return restore(String(args.deletedId), String(args.backupId));
      case "config_sample_sessions":
        return reached(String(args.hookId)).map((s) => ({
          key: s.key,
          label: `${s.cwd.slice(s.cwd.lastIndexOf("/") + 1)} \u00b7 ${s.key.slice(0, 8)}`,
        }));
      case "config_hook_session_sample": {
        await new Promise((r) => setTimeout(r, 300));
        const got = fake.sessionSamples?.[String(args.sessionKey)];
        if (!got) throw "This session has nothing to sample for this hook yet";
        return got;
      }
      case "config_move_key":
        return moveKey(String(args.itemId), String(args.name), String(args.profileName));
      default:
        throw NOT_HERE;
    }
  };
}
