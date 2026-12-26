import { Component, type ReactNode, Suspense, useEffect, useRef, useState } from "react";
import { type ViewerFile, viewerClose, viewerOpen, viewerOpenDefault } from "../api";
import { Header } from "./header/Header";
import { messageOf, useNotice } from "./header/useNotice";
import { VIEWS } from "./kinds";
import type { ViewerTabProps } from "./types";
import { useStamp } from "./useStamp";
import "./viewer.css";

type Opened = { file: ViewerFile } | { error: string } | null;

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

  const again = () => setReopen((n) => n + 1);

  if (!opened) return <Shell body={<Line text="Opening…" />} />;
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

  let body: ReactNode;
  if (gone) {
    // The id may only have been dropped, so Reload opens the path again.
    body = <Line text="The file was moved or deleted" action="Reload" onAction={again} />;
  } else if (file.tooLarge) {
    body = <DefaultApp id={file.id} text="Too large to show here" />;
  } else if (file.kind === "other") {
    body = <DefaultApp id={file.id} text="This file is not shown here" />;
  } else {
    const View = VIEWS[file.kind];
    body = (
      <Guard key={file.id} reloadKey={reloadKey} onReload={bump}>
        <Suspense fallback={<p role="status">Loading…</p>}>
          <View
            file={file}
            line={props.line}
            mode={props.mode}
            opened={props.opened}
            cwd={props.cwd}
            visible={visible}
            reloadKey={reloadKey}
            openFile={props.openFile}
          />
        </Suspense>
      </Guard>
    );
  }

  return (
    <Shell
      header={<Header file={file} cwd={props.cwd} onReload={gone ? again : bump} />}
      body={body}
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
