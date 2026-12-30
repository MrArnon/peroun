import { useEffect, useId, useRef, useState } from "react";
import type { BranchList, RepoState } from "../../api";
import { gitBranches } from "../scmApi";
import { visibleText } from "../visible";
import { Item, useMenu } from "./menu";

type Branch = BranchList["branches"][number];

// The core checks the rest of git's rules.
export function nameProblem(name: string): string | null {
  if (name.startsWith("-")) return "A branch name cannot start with -";
  if (name.includes("..")) return "A branch name cannot hold ..";
  for (const ch of name) {
    const code = ch.charCodeAt(0);
    if (code < 32 || code === 127) return "A branch name cannot hold a control character";
    if (/\s/.test(ch)) return "A branch name cannot hold a space";
    if (/\p{Cf}/u.test(ch)) return "A branch name cannot hold a hidden character";
  }
  return null;
}

export function branchLabel(s: RepoState): string {
  if (s.unborn) return `No commits yet on ${s.branch ?? "this branch"}`;
  return s.branch ?? `Detached at ${(s.head ?? "").slice(0, 7)}`;
}

// An informative line the arrow keys still reach in menu mode.
const Note = ({ children }: { children: string }) => (
  <div role="menuitem" aria-disabled="true" tabIndex={-1} className="scm-note">
    {children}
  </div>
);

type Props = {
  cwd: string;
  state: RepoState;
  held: string | null;
  onSwitch: (name: string, remote: boolean) => void;
  onCreate: (name: string) => void;
};

export function BranchMenu({ cwd, state, held, onSwitch, onCreate }: Props) {
  const [list, setList] = useState<BranchList | null>(null);
  const [failed, setFailed] = useState(false);
  const [filter, setFilter] = useState("");
  const [name, setName] = useState<string | null>(null);
  const run = useRef(0);
  const field = useRef<HTMLInputElement>(null);
  const why = useId();
  const m = useMenu(() => {
    const at = ++run.current;
    setList(null);
    setFilter("");
    setName(null);
    setFailed(false);
    gitBranches(cwd).then(
      (l) => at === run.current && setList(l),
      () => at === run.current && setFailed(true),
    );
  });
  const creating = name !== null;
  useEffect(() => {
    if (creating) field.current?.focus();
  }, [creating]);

  const shown = (b: Branch) => b.name.toLowerCase().includes(filter.toLowerCase());
  const all = list?.branches ?? [];
  const local = all.filter((b) => !b.remote);
  const names = new Set(local.map((b) => b.name));
  const remote = all.filter((b) => b.remote && !names.has(b.name.replace(/^[^/]*\//, "")));
  const pick = (go: () => void) => {
    m.close(true);
    go();
  };
  const problem = name ? nameProblem(name) : null;
  const create = () => {
    if (!name || problem || held) return;
    pick(() => onCreate(name));
  };

  return (
    <span className="scm-anchor">
      <button type="button" className="scm-branch" {...m.trigger}>
        {visibleText(branchLabel(state))}
      </button>
      {m.open && (
        // A dialog, so the fields sit beside the menu rather than in it.
        <div {...m.list} role="dialog" aria-label="Switch or create a branch">
          <input
            className="scm-filter"
            aria-label="Filter branches"
            placeholder="Filter"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
          />
          <div role="menu" aria-label="Branches" className="scm-items">
            {failed && <Note>Could not list the branches</Note>}
            {list && all.length === 0 && <Note>No branches yet</Note>}
            {local.filter(shown).map((b) => (
              <Item
                key={b.name}
                role="menuitemradio"
                aria-checked={b.current}
                reason={held}
                onRun={() =>
                  pick(() => {
                    if (!b.current) onSwitch(b.name, false);
                  })
                }
              >
                <span className="scm-check" aria-hidden="true">
                  {b.current ? "✓" : ""}
                </span>
                {visibleText(b.name)}
              </Item>
            ))}
            {list?.truncated && <Note>More branches than are listed</Note>}
            {!creating && (
              <Item reason={held} onRun={() => setName("")}>
                Create branch…
              </Item>
            )}
            {remote.some(shown) && (
              // biome-ignore lint/a11y/useSemanticElements: a menu cannot own a fieldset
              <div role="group" aria-label="Remote" className="scm-group">
                <span className="scm-legend" aria-hidden="true">
                  Remote
                </span>
                {remote.filter(shown).map((b) => (
                  <Item key={b.name} reason={held} onRun={() => pick(() => onSwitch(b.name, true))}>
                    {visibleText(b.name)}
                  </Item>
                ))}
              </div>
            )}
          </div>
          {creating && (
            <>
              <input
                ref={field}
                className="scm-filter"
                aria-label="New branch name"
                aria-invalid={problem ? true : undefined}
                aria-describedby={problem ? why : undefined}
                value={name}
                onChange={(e) => setName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key !== "Enter") return;
                  e.preventDefault();
                  create();
                }}
              />
              <div role="menu" aria-label="New branch" className="scm-items">
                <Item
                  reason={problem ?? held ?? (name ? null : "Write a branch name")}
                  onRun={create}
                >
                  Create
                </Item>
              </div>
            </>
          )}
          {problem && (
            <div id={why} className="scm-invalid">
              {problem}
            </div>
          )}
        </div>
      )}
    </span>
  );
}
