import { HOOK_EVENTS } from "../limits";
import type { ConfigOverview, HookRow, Level } from "../types";
import { forLevel, type OpenDrill } from "./drill";
import { HookRowView } from "./HookRowView";
import { joinWords, LEVEL_WORDS, Text, targetOf, writableLevels } from "./text";

type Props = { overview: ConfigOverview; open: OpenDrill };

const ORDER = new Map(HOOK_EVENTS.map((e, i) => [e.event, i]));

function byEvent(hooks: HookRow[]): [string, HookRow[]][] {
  const groups = new Map<string, HookRow[]>();
  for (const h of hooks) groups.set(h.event, [...(groups.get(h.event) ?? []), h]);
  const known = (e: string) => ORDER.get(e) ?? HOOK_EVENTS.length;
  return [...groups].sort(([a], [b]) => known(a) - known(b));
}

function AllHooks({ overview, open }: Props) {
  const writable = writableLevels(overview);
  const off = overview.allHooksOff;
  const words = off.map((l) => LEVEL_WORDS[l]);
  const backOn = off.filter((l): l is Level => writable.includes(l));
  if (off.length > 0) {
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
  if (writable.length === 0) return null;
  return (
    <div className="cfg-all-hooks">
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

export function HooksTab({ overview, open }: Props) {
  const writable = writableLevels(overview);
  const add = () =>
    open(
      forLevel("Add hook", writable, (level) => ({
        kind: "hook",
        title: `Add hook at ${LEVEL_WORDS[level]} level`,
        request: { kind: "add", target: targetOf(overview, level), event: null },
      })),
    );
  return (
    <div className="cfg-tab">
      <AllHooks overview={overview} open={open} />
      {overview.status !== null && (
        <p className="cfg-line">
          <Text text={overview.status} />
        </p>
      )}
      {writable.length > 0 && (
        <button type="button" className="cfg-button" onClick={add}>
          Add hook
        </button>
      )}
      {overview.hooks.length === 0 && <p className="cfg-line">No hooks</p>}
      {byEvent(overview.hooks).map(([event, rows]) => (
        <section key={event} className="cfg-group">
          <h3>
            <Text text={event} />
          </h3>
          <ul className="cfg-hooks">
            {rows.map((h) => (
              <HookRowView key={h.id} hook={h} open={open} />
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
