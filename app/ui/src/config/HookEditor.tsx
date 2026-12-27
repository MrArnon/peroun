import { configHookRemove, configHookSetOn } from "./configApi";
import type { HookEditorProps } from "./HookEditorSlot";
import "./hooks.css";
import { HookForm } from "./hooks/HookForm";
import { AllHooks, ReviewNow } from "./hooks/Switches";
import { TestRun } from "./hooks/TestRun";

export function HookEditor({ request, overview, onDone }: HookEditorProps) {
  switch (request.kind) {
    case "add":
      return <HookForm add={request} hookId={null} overview={overview} onDone={onDone} />;
    case "edit":
      return (
        <HookForm
          key={request.hookId}
          add={null}
          hookId={request.hookId}
          overview={overview}
          onDone={onDone}
        />
      );
    case "run":
      return <TestRun hookId={request.hookId} overview={overview} />;
    case "remove":
      return (
        <ReviewNow
          key={request.hookId}
          make={() => configHookRemove(request.hookId)}
          line="Removes the hook from its file"
          onDone={onDone}
        />
      );
    case "switch":
      return (
        <ReviewNow
          key={`${request.hookId}/${request.on}`}
          make={() => configHookSetOn(request.hookId, request.on)}
          line={
            request.on
              ? "Puts the hook back in its file, so its command runs again"
              : "Takes the hook out of its file; Peroun keeps it so you can turn it on again"
          }
          onDone={onDone}
        />
      );
    case "allHooks":
      return (
        <AllHooks
          key={`${request.target.level}/${request.off}`}
          level={request.target.level}
          off={request.off}
          overview={overview}
          onDone={onDone}
        />
      );
  }
}
