type Props = {
  checked: boolean;
  label: string;
  disabled?: boolean;
  busy?: boolean;
  locked?: boolean;
  onChange: (next: boolean) => void;
};

export function Switch({ checked, label, disabled, busy, locked, onChange }: Props) {
  return (
    <button
      type="button"
      role="switch"
      className="ext-switch"
      aria-checked={checked}
      aria-label={label}
      title={label}
      disabled={disabled}
      aria-disabled={busy || locked || undefined}
      aria-busy={busy || undefined}
      onClick={() => !busy && !locked && onChange(!checked)}
    >
      <span className="ext-switch-thumb" aria-hidden="true" />
    </button>
  );
}
