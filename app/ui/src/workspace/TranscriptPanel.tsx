import { Suspense, useEffect, useRef, useState } from "react";
import { sessionParent } from "../api";
import { lazyPart, whenIdle } from "../ui/lazyPart";

const TranscriptView = lazyPart(
  () => import("../TranscriptView").then((m) => m.TranscriptView),
  () => <p role="alert">The transcript could not load.</p>,
);
whenIdle(() => void TranscriptView.preload());

type Props = {
  sessionId: string;
  onOpenTerminal: (sessionId: string) => void;
  onContinue: (sessionId: string) => void;
  onError: (e: unknown) => void;
};

export function TranscriptPanel({ sessionId, onOpenTerminal, onContinue, onError }: Props) {
  const [parentId, setParentId] = useState<string | null>(null);
  const report = useRef(onError);
  report.current = onError;

  useEffect(() => {
    let alive = true;
    setParentId(null);
    Promise.resolve()
      .then(() => sessionParent(sessionId))
      .then(
        (p) => alive && setParentId(p ?? null),
        (e) => alive && report.current(e),
      );
    return () => {
      alive = false;
    };
  }, [sessionId]);

  return (
    <Suspense>
      <TranscriptView
        sessionId={sessionId}
        parentId={parentId}
        onOpenTerminal={onOpenTerminal}
        onContinue={onContinue}
      />
    </Suspense>
  );
}
