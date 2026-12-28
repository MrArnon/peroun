import type { LiveSession } from "../api";
import type { ConfigTarget, Preview } from "../config/types";
import type { DemoItem, OffHook } from "./configData";
import {
  type ConfigFake,
  categoriesOf,
  edited,
  groupsOf,
  masked,
  NOT_HERE,
  overviewOf,
  parse,
  reachOf,
  textOf,
} from "./fakeConfig";
import { makeExtraCommand } from "./fakeConfigExtras";
import { diffOf } from "./viewerDiff";

type Args = Record<string, unknown>;
// add: a file the save puts back; warning: what the save says after it
export type Pending = {
  itemId: string;
  after: string;
  offAdd?: OffHook;
  offDrop?: OffHook;
  add?: DemoItem;
  deletedId?: string;
  warning?: string;
};

const STAMP = Date.UTC(2026, 11, 26, 9, 30);

/** Answers the configuration commands from `fake`; `live` gives the open sessions. */
export function makeConfigCommand(fake: ConfigFake, live: () => LiveSession[]) {
  let version = 1;
  let next = 0;
  const pending = new Map<string, Pending>();

  const item = (id: string) => {
    const found = fake.items.find((i) => i.id === id);
    if (!found) throw "The file was moved or deleted";
    return found;
  };
  const settingsAt = ({ level, folder }: ConfigTarget) => {
    const here = level === "user" || level === "managed" ? null : folder;
    const found = fake.items.find(
      (i) => i.kind === "settings" && i.level === level && i.folder === here,
    );
    if (!found) throw NOT_HERE;
    return found;
  };
  const preview = (
    of: DemoItem,
    after: string,
    categories: string[],
    commands: string[] = [],
    extra: Omit<Pending, "itemId" | "after"> = {},
  ): Preview => {
    const previewId = `demo-preview-${++next}`;
    pending.set(previewId, { itemId: of.id, after, ...extra });
    return {
      previewId,
      label: of.name,
      path: of.path,
      diff: diffOf(of.name, masked(of.text), masked(after), 3),
      problems: [],
      warnings: [],
      commands,
      reach: fake.reach ?? reachOf(of, live(), categories),
    };
  };

  const hookAt = (hookId: string) => {
    const [itemId = "", rest = ""] = hookId.split("/");
    const of = item(itemId);
    const off = /^off-(\d+)$/.exec(rest);
    if (off) {
      const record = fake.off.filter((o) => o.itemId === itemId)[Number(off[1])];
      if (!record) throw "This hook is no longer listed";
      return { of, record };
    }
    const [event = "", g, h] = rest.split("-");
    const group = groupsOf(parse(of.text))[event]?.[Number(g)];
    const hook = group?.hooks?.[Number(h)];
    if (!group || !hook) throw "This hook is no longer listed";
    return { of, at: { event, g: Number(g), h: Number(h) }, matcher: group.matcher ?? null, hook };
  };
  const place = (of: DemoItem, event: string) =>
    `${of.level[0]?.toUpperCase()}${of.level.slice(1)} ${of.name}, ${event}`;

  const switchHook = (hookId: string, on: boolean): Preview => {
    const found = hookAt(hookId);
    const value = parse(found.of.text);
    const all = groupsOf(value);
    if ("record" in found && found.record) {
      if (!on) throw NOT_HERE;
      const o = found.record;
      const groups = all[o.event] ?? [];
      const same = groups.find((g) => (g.matcher ?? null) === o.matcher);
      const hook = {
        type: "command",
        command: o.command,
        ...(o.timeout ? { timeout: o.timeout } : {}),
      };
      if (same) same.hooks = [...(same.hooks ?? []), hook];
      else groups.push({ ...(o.matcher === null ? {} : { matcher: o.matcher }), hooks: [hook] });
      value.hooks = { ...all, [o.event]: groups };
      const line = `${place(found.of, o.event)}: ${o.command}`;
      return preview(found.of, textOf(value), ["hooks"], [line], { offDrop: o });
    }
    if (on || !("at" in found) || !found.at) throw NOT_HERE;
    const { event, g, h } = found.at;
    const groups = all[event] ?? [];
    groups[g]?.hooks?.splice(h, 1);
    const left = groups.filter((x) => (x.hooks?.length ?? 0) > 0);
    value.hooks = { ...all, [event]: left };
    if (left.length === 0) delete (value.hooks as Record<string, unknown>)[event];
    const offAdd: OffHook = {
      itemId: found.of.id,
      event,
      matcher: found.matcher,
      command: found.hook.command ?? "",
      timeout: found.hook.timeout ?? null,
    };
    return preview(found.of, textOf(value), ["hooks"], [], { offAdd });
  };

  const save = (previewId: string) => {
    const p = pending.get(previewId);
    if (!p) return { kind: "conflict" };
    pending.clear();
    if (p.add) fake.items.push(p.add);
    item(p.itemId).text = p.after;
    if (p.offAdd) fake.off.push(p.offAdd);
    if (p.offDrop) fake.off = fake.off.filter((o) => o !== p.offDrop);
    if (p.deletedId) fake.deleted = fake.deleted?.filter((d) => d.id !== p.deletedId);
    version += 1;
    return { kind: "saved", itemId: p.itemId, warning: p.warning ?? null };
  };
  const extra = makeExtraCommand(fake, live, { item, preview });

  const sample = (hookId: string) => {
    const found = hookAt(hookId);
    const event = found.record?.event ?? found.at?.event ?? "";
    const input = { command: "rm -rf ../shared/build", description: "Clean the build" };
    const value = {
      session_id: "demo-session-alpha",
      cwd: found.of.folder,
      hook_event_name: event,
    };
    return JSON.stringify({ ...value, tool_name: "Bash", tool_input: input }, null, 2);
  };

  return async (cmd: string, args: Args = {}): Promise<unknown> => {
    switch (cmd) {
      case "config_overview":
        return overviewOf(fake, (args.folder as string | null) ?? null, version);
      case "config_stamps":
        return `demo-stamp-${version}`;
      case "config_preview": {
        const of = settingsAt(args.target as ConfigTarget);
        const edits = (args.edits ?? []) as Parameters<typeof edited>[1];
        return preview(of, edited(of.text, edits), categoriesOf(edits));
      }
      case "config_save":
        return save(String(args.previewId));
      case "config_open":
        return item(String(args.itemId)).path;
      case "config_check": {
        const of = item(fake.check ?? "");
        const after = String(args.text);
        return { ...preview(of, after, ["instructions"]), previewId: null };
      }
      case "config_hook_set_on":
        return switchHook(String(args.hookId), Boolean(args.on));
      case "config_hook_sample":
        return sample(String(args.hookId));
      case "config_hook_run":
        await new Promise((r) => setTimeout(r, 400));
        return fake.run;
      case "config_backups":
        return [
          { id: "demo-backup-2", ms: STAMP, bytes: 412 },
          { id: "demo-backup-1", ms: STAMP - 86_400_000, bytes: 388 },
        ];
      case "config_pick_folder":
        return null;
      default:
        return extra(cmd, args);
    }
  };
}
