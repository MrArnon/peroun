import {
  Component,
  type ReactNode,
  Suspense,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { type Preview, type ViewerFile, viewerClose, viewerOpen, viewerOpenDefault } from "../api";
import { ConfigDiffSlot } from "../config/ConfigDiffSlot";
import { isDirty, isParked, subscribeDirty } from "../editor/dirty";
import type { EditorProps } from "../editor/types";
import { EDITABLE, EDITOR } from "./editing";
import { Header } from "./header/Header";
import { messageOf, useNotice } from "./header/useNotice";
import { VIEWS } from "./kinds";
import { SessionLinksContext } from "./openFile";
import { SystemPreviewSlot } from "./system/SystemPreviewSlot";
import type { ViewerTabProps } from "./types";
import { useStamp } from "./useStamp";
import "./viewer.css";

type Opened = { file: ViewerFile } | { error: string } | null;
type Review = { preview: Preview; outcome: string | null; answer: (go: boolean) => void };

const failed = (file: ViewerFile): Preview => ({
  previewId: null,
  label: file.name,
  path: file.path,
  diff: { path: file.path, status: "modified", binary: false, tooLarge: false, hunks: [] },
  problems: [],
  warnings: [],
  commands: [],
  reach: { sessions: 0, restart: 0, categories: [] },
});

function Line(props: { text: string; action?: string; onAction?: () => void }) {
  return (
    <div className="viewer-line" role="status">
      <p>{props.text}</p>
      {props.action && (
        <button type="button" onClick={props.onAction}>
          {props.action}
        </button>
      )}
    </div>
  );
}

type GuardProps = { reloadKey: number; onReload: () => void; children: ReactNode };

// A reload retries a failed view; a working one keeps its place, so it is never remounted.
class Guard extends Component<GuardProps, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  componentDidUpdate(prev: GuardProps) {
    if (prev.reloadKey !== this.props.reloadKey && this.state.failed) {
      this.setState({ failed: false });
    }
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <Line text="This view could not be shown" action="Reload" onAction={this.props.onReload} />
    );
  }
}

function DefaultApp(props: { id: string; text: string }) {
  const { notice, run } = useNotice();
  return (
    <>
      <Line
        text={props.text}
        action="Open in default app"
        onAction={() => run(() => viewerOpenDefault(props.id))}
      />
      <p className="viewer-notice" role="status">
        {notice}
      </p>
    </>
  );
}

export function ViewerView(props: ViewerTabProps) {
  const { path, epoch, visible } = props;
  const [opened, setOpened] = useState<Opened>(null);
  const [reopen, setReopen] = useState(0);
  const links = useContext(SessionLinksContext);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a reopen opens the path again
  useEffect(() => {
    let live = true;
    let id: string | null = null;
    setOpened(null);
    viewerOpen(path)
      .then((file) => {
        if (!live) {
          viewerClose(file.id).catch(() => {});
          return;
        }
        id = file.id;
        setOpened({ file });
      })
      .catch((e: unknown) => live && setOpened({ error: messageOf(e) }));
    return () => {
      live = false;
      if (id) viewerClose(id).catch(() => {});
    };
  }, [path, reopen]);

  const file = opened && "file" in opened ? opened.file : null;
  // A failed reopen still names the file, so the tab keeps its header.
  const known = useRef<{ path: string; file: ViewerFile } | null>(null);
  if (file) known.current = { path, file };
  const { reloadKey, gone, bump } = useStamp(file?.id ?? null, visible);

  // A hidden tab only remembers the turn end and reloads when it is shown.
  const lastEpoch = useRef(epoch);
  const stale = useRef(false);
  useEffect(() => {
    if (lastEpoch.current !== epoch) {
      lastEpoch.current = epoch;
      stale.current = true;
    }
    if (!stale.current || !visible) return;
    stale.current = false;
    bump();
  }, [epoch, visible, bump]);

  // Parked text, once seen, stays shown until it is dropped: the editor takes it back when it mounts.
  const editing = props.mode === "edit";
  const [held, setHeld] = useState({ path, on: isParked(path) });
  if (held.path !== path) setHeld({ path, on: isParked(path) });
  const parked = held.path === path && held.on;
  // biome-ignore lint/correctness/useExhaustiveDependencies: read when what the tab shows changes
  useEffect(() => {
    if (isParked(path)) setHeld((h) => (h.on && h.path === path ? h : { path, on: true }));
  }, [path, opened, gone, editing]);
  useEffect(
    () =>
      subscribeDirty(() => {
        if (!isDirty(path) && !isParked(path)) setHeld({ path, on: false });
      }),
    [path],
  );

  const again = () => setReopen((n) => n + 1);
  const [review, setReview] = useState<Review | null>(null);
  const answering = useRef<((go: boolean) => void) | null>(null);
  useEffect(() => () => answering.current?.(false), []);
  // A config tab saves only after the core's check, shown in the review dialog.
  const gate = (shown: ViewerFile) => (text: string, lineEnds: "lf" | "crlf") =>
    new Promise<boolean>((resolve) => {
      const answer = (go: boolean) => {
        answering.current = null;
        setReview(null);
        resolve(go);
      };
      answering.current = answer;
      const show = (preview: Preview, outcome: string | null) =>
        answering.current === answer && setReview({ preview, outcome, answer });
      import("../config/configApi")
        .then((m) => m.configCheck(shown.id, text, lineEnds))
        .then(
          // A check has no preview to save: Save hands the text back to the editor.
          (p) => show(p.problems.length > 0 ? p : { ...p, previewId: p.previewId ?? "" }, null),
          (e: unknown) => show(failed(shown), messageOf(e)),
        );
    });
  const topLine = useRef<number | null>(null);
  const onTopLine = (line: number) => {
    topLine.current = line;
  };
  const editor = (shown: ViewerFile | null, isGone: boolean) => {
    const editorProps: EditorProps = {
      path,
      file: shown,
      line: props.line,
      column: props.column ?? null,
      cwd: props.cwd,
      visible,
      reloadKey,
      opened: props.opened,
      agentBusy: props.agentBusy ?? false,
      openFile: props.openFile,
      onMode: props.onMode ?? (() => {}),
      gone: isGone,
      beforeSave: props.config && shown ? gate(shown) : undefined,
      onRetargetTab: props.onRetargetTab,
    };
    return (
      <Guard key={shown?.id ?? path} reloadKey={reloadKey} onReload={bump}>
        <Suspense fallback={<p role="status">Loading…</p>}>
          <EDITOR {...editorProps} />
        </Suspense>
      </Guard>
    );
  };

  if (!opened) return <Shell body={<Line text="Opening…" />} />;
  // Parked text shows whatever the mode, so it can still be copied.
  if (!file && parked) return <Shell body={editor(null, true)} />;
  if (!file) {
    const last = known.current?.path === path ? known.current.file : null;
    return (
      <Shell
        header={last && <Header file={last} cwd={props.cwd} onReload={again} />}
        body={
          <Line text={"error" in opened ? opened.error : ""} action="Reload" onAction={again} />
        }
      />
    );
  }

  const editable = EDITABLE.has(file.kind);
  let body: ReactNode;
  if (editable && (editing || (gone && parked))) {
    body = editor(file, gone);
  } else if (gone) {
    // The id may only have been dropped, so Reload opens the path again.
    body = <Line text="The file was moved or deleted" action="Reload" onAction={again} />;
  } else if (file.tooLarge) {
    body = <DefaultApp id={file.id} text="Too large to show here" />;
  } else if (file.kind === "other") {
    body = (
      <>
        <DefaultApp id={file.id} text="This file is not shown here" />
        <SystemPreviewSlot file={file} reason="other" />
      </>
    );
  } else {
    const View = VIEWS[file.kind];
    body = (
      <Guard key={file.id} reloadKey={reloadKey} onReload={bump}>
        <Suspense fallback={<p role="status">Loading…</p>}>
          <View
            file={file}
            line={props.line}
            mode={editing ? "file" : props.mode}
            opened={props.opened}
            cwd={props.cwd}
            visible={visible}
            reloadKey={reloadKey}
            openFile={props.openFile}
            column={props.column ?? null}
            agentBusy={props.agentBusy ?? false}
            sendToSession={links?.sendToSession}
            reviewSessions={links?.reviewSessions}
            onMode={props.onMode}
            onTopLine={onTopLine}
          />
        </Suspense>
      </Guard>
    );
  }

  const onEdit =
    editable && !editing && props.onMode
      ? () => props.onMode?.("edit", topLine.current ?? undefined)
      : undefined;
  return (
    <Shell
      header={
        <Header
          file={file}
          cwd={props.cwd}
          onReload={gone && !editing ? again : bump}
          onEdit={onEdit}
        />
      }
      body={
        <>
          {body}
          {review && (
            <ConfigDiffSlot
              preview={review.preview}
              busy={false}
              outcome={review.outcome}
              onSave={() => review.answer(true)}
              onCancel={() => review.answer(false)}
            />
          )}
        </>
      }
    />
  );
}

// Focusable so a click on empty space keeps ⌘Y inside the view.
function Shell(props: { header?: ReactNode; body: ReactNode }) {
  return (
    <section className="viewer" tabIndex={-1}>
      {props.header}
      <div className="viewer-body">{props.body}</div>
    </section>
  );
}

// Keeps each kind's chunk built, and the lazy-only wrappers in this chunk, before the views use them.
export { VIEWS } from "./kinds";
export * as viewerApi from "./viewerApi";

export default ViewerView;
