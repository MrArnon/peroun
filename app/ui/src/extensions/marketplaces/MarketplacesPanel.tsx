import "../plugins/plugins.css";
import "./marketplaces.css";
import { type FormEvent, useCallback, useEffect, useId, useRef, useState } from "react";
import {
  type ActionMessage,
  extMarketplaceAction,
  extMarketplaces,
  type Marketplace,
  type MarketplaceAction,
  type MarketplaceActionRequest,
  onExtChanged,
  type SourceKind,
} from "../api";
import type { PanelProps } from "../ExtensionsView";
import { ExtIcon } from "../icons";
import { ActionsMenu } from "../parts/ActionsMenu";
import { StatusShape } from "../parts/StatusShape";
import { neighbour, useFocusRescue } from "../plugins/focusRescue";
import { errorMessage, plural } from "../plugins/text";

const KIND: Record<SourceKind, string> = {
  gitHub: "GitHub",
  git: "Git",
  directory: "Folder",
  file: "File",
  url: "Web address",
  other: "Other",
};

type Pending = { action: MarketplaceAction; text: string };

const ALL = "\u0000all";

export function MarketplacesPanel({ jobs, visible }: PanelProps) {
  const [markets, setMarkets] = useState<Marketplace[] | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [changes, setChanges] = useState(0);
  const [source, setSource] = useState("");
  const [sourceError, setSourceError] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const addingRef = useRef(false);
  const [pending, setPending] = useState<ReadonlyMap<string, Pending>>(new Map());
  const running = useRef(new Set<string>());
  const rows = useRef(new Map<string, HTMLLIElement>());
  const heading = useRef<HTMLHeadingElement>(null);
  const rescue = useFocusRescue();
  const loadedAt = useRef<number | null>(null);
  const seq = useRef(0);
  const hintId = useId();
  const errorId = useId();
  const fieldId = useId();

  const load = useCallback(async () => {
    const at = ++seq.current;
    setLoading(true);
    const o = await jobs.run<Marketplace[]>(() => extMarketplaces());
    if (at !== seq.current) return;
    setLoading(false);
    if (o.ok) {
      setError(null);
      setMarkets(o.result);
    } else {
      setError(errorMessage(o.error));
      jobs.toast(errorMessage(o.error), "error");
    }
  }, [jobs]);

  useEffect(() => onExtChanged((e) => e.what === "marketplaces" && setChanges((n) => n + 1)), []);

  useEffect(() => {
    if (!visible || loadedAt.current === changes) return;
    loadedAt.current = changes;
    void load();
  }, [visible, changes, load]);

  const track = async (key: string, text: string, req: MarketplaceActionRequest) => {
    if (running.current.has(key)) return null;
    running.current.add(key);
    setPending((m) => new Map(m).set(key, { action: req.action, text }));
    try {
      return await act(req);
    } finally {
      running.current.delete(key);
      setPending((m) => {
        const next = new Map(m);
        next.delete(key);
        return next;
      });
    }
  };

  const remove = async (name: string) => {
    const row = rows.current.get(name);
    if (running.current.has(name)) return;
    if (row)
      rescue.arm(
        row,
        neighbour(row, () => heading.current),
      );
    const o = await track(name, `Removing ${name}…`, { action: "remove", name });
    if (!o?.ok) rescue.disarm();
  };

  const act = async (req: MarketplaceActionRequest) => {
    const o = await jobs.run<ActionMessage>(() => extMarketplaceAction(req));
    if (o.ok) {
      if (o.result?.message) jobs.toast(o.result.message);
    } else if (o.error.code === "declined") jobs.toast("Cancelled");
    else if (!(req.action === "add" && o.error.code === "invalidInput")) {
      jobs.toast(errorMessage(o.error), "error");
    }
    return o;
  };

  const add = async (e: FormEvent) => {
    e.preventDefault();
    const value = source.trim();
    if (!value || addingRef.current) return;
    addingRef.current = true;
    setAdding(true);
    setSourceError(null);
    const o = await act({ action: "add", source: value });
    addingRef.current = false;
    setAdding(false);
    if (o.ok) {
      setSource("");
      setSourceError(null);
    } else if (o.error.code === "invalidInput") setSourceError(errorMessage(o.error));
  };

  const working = [...pending.values()].map((w) => w.text);
  const statusText = [...(loading ? ["Loading…"] : []), ...working].join(" ");
  const all = pending.get(ALL);

  return (
    <div className="plg-panel">
      <form className="mkt-add" onSubmit={add} aria-label="Add a marketplace">
        <h3 className="plg-heading">Add a marketplace</h3>
        <label className="mkt-label" htmlFor={fieldId}>
          Source
        </label>
        <div className="mkt-input-row">
          <input
            id={fieldId}
            type="text"
            value={source}
            placeholder="owner/repo, a git URL, a folder, or an https URL"
            spellCheck={false}
            autoComplete="off"
            aria-invalid={sourceError ? true : undefined}
            aria-describedby={sourceError ? `${errorId} ${hintId}` : hintId}
            onChange={(e) => setSource(e.target.value)}
          />
          <button
            type="submit"
            className="plg-button"
            aria-disabled={adding || undefined}
            aria-busy={adding || undefined}
          >
            Add
          </button>
        </div>
        {sourceError && (
          <p id={errorId} className="plg-error" role="alert">
            {sourceError}
          </p>
        )}
        <p id={hintId} className="plg-muted">
          Adding downloads the marketplace with the agent’s tools.
        </p>
      </form>
      <div className="plg-available-head">
        <h3 ref={heading} tabIndex={-1} className="plg-heading">
          {markets === null ? "Marketplaces" : `Marketplaces · ${markets.length}`}
        </h3>
        <button
          type="button"
          className="ext-icon-button"
          aria-label="Refresh marketplaces"
          title="Refresh marketplaces"
          onClick={() => void load()}
        >
          <ExtIcon name="refresh" />
        </button>
      </div>
      <p className="plg-status" role="status">
        {working.length > 0 ? <StatusShape kind="busy" text={statusText} /> : statusText}
      </p>
      {error && (
        <p className="plg-error" role="alert">
          {error}
        </p>
      )}
      {markets !== null && markets.length === 0 && (
        <p className="plg-muted">No marketplaces added.</p>
      )}
      <ul className="plg-list" aria-label="Marketplaces">
        {(markets ?? []).map((m) => {
          const busy = pending.get(m.name);
          const updating = busy?.action === "update";
          return (
            <li
              key={m.name}
              ref={(el) => {
                if (el) rows.current.set(m.name, el);
                else rows.current.delete(m.name);
              }}
              className="plg-row"
              aria-busy={busy ? true : undefined}
            >
              <div className="plg-line">
                <span className="plg-name">{m.name}</span>
                <span className="plg-end">
                  <button
                    type="button"
                    className="ext-icon-button"
                    aria-label={updating ? `Updating ${m.name}…` : `Update ${m.name}`}
                    title={updating ? `Updating ${m.name}…` : `Update ${m.name}`}
                    aria-disabled={busy ? true : undefined}
                    aria-busy={updating || undefined}
                    onClick={() =>
                      void track(m.name, `Updating ${m.name}…`, { action: "update", name: m.name })
                    }
                  >
                    {updating ? (
                      <StatusShape kind="busy" text="" showText={false} />
                    ) : (
                      <ExtIcon name="refresh" />
                    )}
                  </button>
                  <ActionsMenu
                    label={`More actions for ${m.name}`}
                    items={[
                      {
                        label: busy?.action === "remove" ? "Removing…" : "Remove…",
                        disabled: busy !== undefined,
                        onSelect: () => void remove(m.name),
                      },
                    ]}
                  />
                </span>
              </div>
              <p className="plg-sub mkt-sub">
                <span className="plg-muted">{`${KIND[m.kind] ?? KIND.other} · `}</span>
                <span className="mkt-source">{m.source}</span>
                {m.plugins !== null && (
                  <span className="plg-muted">{` · ${plural(m.plugins, "plugin", "plugins")}`}</span>
                )}
              </p>
            </li>
          );
        })}
      </ul>
      {markets !== null && markets.length > 0 && (
        <button
          type="button"
          className="plg-button mkt-update-all"
          aria-disabled={all ? true : undefined}
          aria-busy={all ? true : undefined}
          onClick={() => void track(ALL, "Updating all marketplaces…", { action: "update" })}
        >
          {all ? "Updating all…" : "Update all"}
        </button>
      )}
    </div>
  );
}
