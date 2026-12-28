import { useId } from "react";
import { HOOK_EVENTS } from "../limits";
import type { ConfigOverview, HookRow, Level, SettingRow } from "../types";
import { forLevel, type OpenDrill } from "./drill";
import { HookRowView } from "./HookRowView";
import { joinWords, LEVEL_WORDS, ruledOut, rulings, Text, targetOf, writableLevels } from "./text";

type Props = { overview: ConfigOverview; open: OpenDrill };

const ORDER = new Map(HOOK_EVENTS.map((e, i) => [e.event, i]));

function byEvent(hooks: HookRow[]): [string, HookRow[]][] {
  const groups = new Map<string, HookRow[]>();
  for (const h of hooks) groups.set(h.event, [...(groups.get(h.event) ?? []), h]);
  const known = (e: string) => ORDER.get(e) ?? HOOK_EVENTS.length;
  return [...groups].sort(([a], [b]) => known(a) - known(b));
}

const isTrue = (row: SettingRow | undefined) =>
  row?.value.kind === "plain" && row.value.value === true;
const effective = (overview: ConfigOverview, path: string) =>
  overview.effective.find((r) => r.path === path);

function AllHooks({ overview, open }: Props) {
  const writable = writableLevels(overview);
  const off = overview.allHooksOff;
  const words = off.map((l) => LEVEL_WORDS[l]);
  const backOn = off.filter((l): l is Level => writable.includes(l));
  const winner = effective(overview, "disableAllHooks");
  const overridden = winner !== undefined && !isTrue(winner);
  if (off.length > 0 && !overridden) {
    return (
      <div className="cfg-all-hooks">
        <p className="cfg-warn">
          All hooks are off, set at {joinWords(words)} {off.length > 1 ? "levels" : "level"}
        </p>
        {backOn[0] && (
          <button
            type="button"
            className="cfg-button"
            onClick={() =>
              open({
                kind: "hook",
                title: "Turn hooks back on",
                request: {
                  kind: "allHooks",
                  target: targetOf(overview, backOn[0] as Level),
                  off: false,
                },
              })
            }
          >
            Turn hooks back on
          </button>
        )}
      </div>
    );
  }
  const outranked = off.length > 0 && winner && (
    <p className="cfg-line">
      Hooks run: {joinWords(words)} {off.length > 1 ? "levels turn" : "level turns"} them off,
      overridden by {LEVEL_WORDS[winner.level]} level
    </p>
  );
  if (writable.length === 0) return outranked || null;
  return (
    <div className="cfg-all-hooks">
      {outranked}
      <button
        type="button"
        className="cfg-button"
        onClick={() =>
          open(
            forLevel("Turn all hooks off", writable, (level) => ({
              kind: "hook",
              title: `Turn all hooks off at ${LEVEL_WORDS[level]} level`,
              request: { kind: "allHooks", target: targetOf(overview, level), off: true },
            })),
          )
        }
      >
        Turn all hooks off
      </button>
    </div>
  );
}

// Plugin hooks come after the levels' hooks of their event.
export function HooksTab({ overview, open, plugins }: Props & { plugins: HookRow[] }) {
  const writable = writableLevels(overview);
  const ruled = rulings(overview);
  const addRuled = ruledOut(overview, writable);
  const addLine = useId();
  const hooks = [...overview.hooks, ...plugins];
  const add = () =>
    open(
      forLevel("Add hook", writable, (level) => ({
        kind: "hook",
        title: `Add hook at ${LEVEL_WORDS[level]} level`,
        request: { kind: "add", target: targetOf(overview, level), event: null },
      })),
    );
  const managedOnly = [
    effective(overview, "allowManagedHooksOnly"),
    ...overview.settings
      .filter((v) => v.level === "managed")
      .map((v) => v.rows.find((r) => r.path === "allowManagedHooksOnly")),
  ].some(isTrue);
  return (
    <div className="cfg-tab">
      {managedOnly && (
        <p className="cfg-warn">
          The managed policy runs managed hooks only; the hooks of other levels do not run
        </p>
      )}
      <AllHooks overview={overview} open={open} />
      {overview.status !== null && (
        <p className="cfg-line">
          <Text text={overview.status} />
        </p>
      )}
      {(writable.length > 0 || addRuled !== null) && (
        <button
          type="button"
          className="cfg-button"
          disabled={addRuled !== null}
          aria-describedby={addRuled === null ? undefined : addLine}
          onClick={add}
        >
          Add hook
        </button>
      )}
      {addRuled !== null && (
        <p className="cfg-line" id={addLine}>
          <Text text={addRuled} />
        </p>
      )}
      {hooks.length === 0 && <p className="cfg-line">No hooks</p>}
      {byEvent(hooks).map(([event, rows]) => (
        <section key={event} className="cfg-group">
          <h3>
            <Text text={event} />
          </h3>
          <ul className="cfg-hooks">
            {rows.map((h) => (
              <HookRowView
                key={h.id}
                hook={h}
                open={open}
                ruled={h.plugin ? null : (ruled[h.level] ?? null)}
              />
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
