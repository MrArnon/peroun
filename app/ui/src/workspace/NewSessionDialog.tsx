import { useEffect, useRef, useState } from "react";
import { knownRepos, type ProfileOption, profilesList, worktreeRule } from "../api";
import { useModal } from "./useModal";

export type NewSessionValues = {
  repo: string;
  permissionMode: string;
  profileId: string;
  worktree: { description: string; ticket: string } | null;
};

type Props = {
  onStart: (v: NewSessionValues) => void;
  onCancel: () => void;
  onError: (message: string) => void;
};

const CHOOSE = "\u0000choose";
const MODES = ["default", "acceptEdits", "plan"];
const INHERIT: ProfileOption = { id: "inherit", name: "Use my settings" };

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function NewSessionDialog({ onStart, onCancel, onError }: Props) {
  const [repos, setRepos] = useState<string[]>([]);
  const [profiles, setProfiles] = useState<ProfileOption[]>([INHERIT]);
  const [picked, setPicked] = useState<string | null>(null);
  const [folder, setFolder] = useState("");
  const [mode, setMode] = useState("");
  const [profileId, setProfileId] = useState(INHERIT.id);
  const [useWorktree, setUseWorktree] = useState(false);
  const [description, setDescription] = useState("");
  const [ticket, setTicket] = useState("");
  const [needsTicket, setNeedsTicket] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  useModal(form, onCancel);
  const report = useRef(onError);
  report.current = onError;

  const selected = picked ?? repos[0] ?? CHOOSE;
  const repo = selected === CHOOSE ? folder.trim() : selected;

  const missing =
    (repos.length > 0 && repo === "") ||
    (useWorktree && (description.trim() === "" || (needsTicket && ticket.trim() === "")));

  useEffect(() => {
    let alive = true;
    knownRepos().then(
      (r) => alive && setRepos(r),
      (e) => alive && report.current(message(e)),
    );
    profilesList().then(
      (p) => alive && setProfiles(p),
      (e) => alive && report.current(message(e)),
    );
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    setNeedsTicket(false);
    if (!useWorktree || !repo) return;
    let alive = true;
    worktreeRule(repo).then(
      (r) => alive && setNeedsTicket(r?.requiresTicket ?? false),
      (e) => alive && report.current(message(e)),
    );
    return () => {
      alive = false;
    };
  }, [useWorktree, repo]);

  return (
    <div className="modal-backdrop">
      <form
        role="dialog"
        aria-modal="true"
        ref={form}
        aria-label="New session"
        className="modal"
        onSubmit={(e) => {
          e.preventDefault();
          if (missing) return;
          onStart({
            repo,
            permissionMode: mode,
            profileId,
            worktree: useWorktree ? { description, ticket: needsTicket ? ticket : "" } : null,
          });
        }}
      >
        <h2>New session</h2>
        <label>
          Repository
          <select value={selected} onChange={(e) => setPicked(e.target.value)}>
            {repos.map((r) => (
              <option key={r} value={r}>
                {r}
              </option>
            ))}
            <option value={CHOOSE}>Choose folder…</option>
          </select>
        </label>
        {selected === CHOOSE && (
          <label>
            Folder path
            <input type="text" value={folder} onChange={(e) => setFolder(e.target.value)} />
          </label>
        )}
        <label>
          Permission mode
          <select value={mode} onChange={(e) => setMode(e.target.value)}>
            <option value="">Use my settings</option>
            {MODES.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        </label>
        <label>
          Profile
          <select value={profileId} onChange={(e) => setProfileId(e.target.value)}>
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
        <label className="inline">
          <input
            type="checkbox"
            checked={useWorktree}
            onChange={(e) => setUseWorktree(e.target.checked)}
          />
          Use a worktree
        </label>
        {useWorktree && (
          <>
            <label>
              Description
              <input
                type="text"
                value={description}
                onChange={(e) => setDescription(e.target.value)}
              />
            </label>
            {needsTicket && (
              <label>
                Ticket
                <input type="text" value={ticket} onChange={(e) => setTicket(e.target.value)} />
              </label>
            )}
          </>
        )}
        <div className="modal-actions">
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
          <button type="submit" disabled={missing}>
            Start
          </button>
        </div>
      </form>
    </div>
  );
}
