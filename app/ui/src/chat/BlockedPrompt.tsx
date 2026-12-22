export type BlockedPromptProps = {
  prompt: string;
  reason: string;
  onEdit: (text: string) => void;
};

export function BlockedPrompt({ prompt, reason, onEdit }: BlockedPromptProps) {
  return (
    <div className="card blocked-prompt">
      <div className="card-title">Prompt blocked</div>
      <pre className="card-input">{prompt}</pre>
      <div>{reason}</div>
      <div className="card-actions">
        <button type="button" onClick={() => onEdit(prompt)}>
          Edit and resend
        </button>
      </div>
    </div>
  );
}
