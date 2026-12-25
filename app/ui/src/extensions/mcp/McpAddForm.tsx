import { type ReactNode, useId, useRef, useState } from "react";
import { extMcpAdd, type McpAddServer, type Scope } from "../api";
import { DetailsFrame } from "../parts/DetailsFrame";
import type { Jobs } from "../parts/jobs";
import { toLines } from "./HealthSection";
import { KindFields } from "./KindFields";
import { clearValues, type Pair, readPairs } from "./Pairs";

export type Kind = "stdio" | "http" | "sse";
type Props = {
  folder: string | null;
  jobs: Jobs;
  onAdded: (name: string) => void;
  onBack: () => void;
};

const SCOPES: { id: Scope; label: string }[] = [
  { id: "user", label: "You, everywhere" },
  { id: "project", label: "Everyone in this folder" },
  { id: "local", label: "You, in this folder" },
];

export type FieldFn = (id: string, label: string, input: ReactNode, hint?: string) => ReactNode;

export function McpAddForm({ folder, jobs, onAdded, onBack }: Props) {
  const [json, setJson] = useState(false);
  const [name, setName] = useState("");
  const [kind, setKind] = useState<Kind>("stdio");
  const [command, setCommand] = useState("");
  const [args, setArgs] = useState("");
  const [url, setUrl] = useState("");
  const [env, setEnv] = useState<Pair[]>([]);
  const [headers, setHeaders] = useState<Pair[]>([]);
  const [chosen, setChosen] = useState<Scope>("user");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const values = useRef(new Map<number, HTMLInputElement>());
  const jsonBox = useRef<HTMLTextAreaElement>(null);
  const ids = useId();
  const scope: Scope = folder === null ? "user" : chosen;

  const build = (): McpAddServer | string => {
    if (json) {
      const text = jsonBox.current?.value ?? "";
      return text.trim() ? { kind: "json", json: text } : "Paste the server's JSON.";
    }
    if (kind === "stdio") {
      if (!command.trim()) return "Enter the program to run.";
      return {
        kind,
        command: command.trim(),
        args: toLines(args),
        env: readPairs(env, values.current),
      };
    }
    if (!url.trim()) return "Enter the server's address.";
    return { kind, url: url.trim(), headers: readPairs(headers, values.current) };
  };

  const submit = async () => {
    if (busy) return;
    const trimmed = name.trim();
    if (!trimmed) return setError("Enter a name for the server.");
    const server = build();
    if (typeof server === "string") return setError(server);
    setError(null);
    setBusy(true);
    const request = extMcpAdd({ name: trimmed, scope, folder, server });
    const retype = json
      ? "Paste the JSON again."
      : [...values.current.values()].some((el) => el.value !== "")
        ? "Enter the values again."
        : null;
    clearValues(values.current);
    if (jsonBox.current) jsonBox.current.value = "";
    const out = await jobs.run(() => request);
    setBusy(false);
    if (out.ok) {
      jobs.toast(`Added ${trimmed}`);
      onAdded(trimmed);
    } else if (out.error.code === "declined") {
      jobs.toast("Cancelled");
    } else {
      const m = out.error.message;
      setError(retype ? `${m}${/[.!?]$/.test(m) ? "" : "."} ${retype}` : m);
    }
  };

  const field: FieldFn = (id, label, input, hint) => (
    <div className="mcp-field">
      <label htmlFor={`${ids}-${id}`}>{label}</label>
      {input}
      {hint && <span className="mcp-hint">{hint}</span>}
    </div>
  );

  return (
    <DetailsFrame title="Add an MCP server" backLabel="Back to MCP servers" onBack={onBack}>
      <form
        className="mcp-form"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <button type="button" className="dialog-button mcp-mode" onClick={() => setJson((v) => !v)}>
          {json ? "Use the form" : "Paste JSON"}
        </button>
        {field(
          "name",
          "Name",
          <input
            id={`${ids}-name`}
            type="text"
            required
            spellCheck={false}
            value={name}
            onChange={(e) => setName(e.target.value)}
          />,
        )}
        {json ? (
          field(
            "json",
            "Server JSON",
            <textarea id={`${ids}-json`} ref={jsonBox} rows={6} spellCheck={false} />,
            "Values in env and headers are kept in the system keychain.",
          )
        ) : (
          <KindFields
            ids={ids}
            kind={kind}
            setKind={setKind}
            field={field}
            command={command}
            setCommand={setCommand}
            args={args}
            setArgs={setArgs}
            url={url}
            setUrl={setUrl}
            pairs={kind === "stdio" ? env : headers}
            setPairs={kind === "stdio" ? setEnv : setHeaders}
            values={values}
          />
        )}
        <fieldset className="mcp-fieldset">
          <legend>Save for</legend>
          {SCOPES.map((s) => {
            const off = folder === null && s.id !== "user";
            return (
              <label key={s.id} className="mcp-choice">
                <input
                  type="radio"
                  name={`${ids}-scope`}
                  checked={scope === s.id}
                  disabled={off}
                  aria-describedby={off ? `${ids}-nofolder` : undefined}
                  onChange={() => setChosen(s.id)}
                />
                {s.label}
              </label>
            );
          })}
          {folder === null && (
            <span id={`${ids}-nofolder`} className="mcp-hint">
              Choose a folder first
            </span>
          )}
        </fieldset>
        {error && (
          <p className="mcp-error" role="alert">
            {error}
          </p>
        )}
        <div className="mcp-actions">
          <button
            type="submit"
            className="dialog-button"
            data-variant="primary"
            aria-disabled={busy || undefined}
            aria-busy={busy || undefined}
          >
            Add server
          </button>
          <button type="button" className="dialog-button" onClick={onBack}>
            Cancel
          </button>
        </div>
      </form>
    </DetailsFrame>
  );
}
