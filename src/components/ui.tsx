import { useState, type ReactNode } from "react";
import { Check, Copy } from "lucide-react";

export function MacSwitch({
  checked,
  onChange,
  disabled,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`relative inline-flex h-[18px] w-[32px] shrink-0 items-center rounded-full transition-colors duration-150 focus:outline-none focus-visible:ring-2 focus-visible:ring-blue-500/40 ${
        checked
          ? "bg-blue-500 dark:bg-blue-500"
          : "bg-neutral-300/90 dark:bg-neutral-700"
      } ${disabled ? "opacity-50" : ""}`}
    >
      <span
        className={`inline-block h-[14px] w-[14px] transform rounded-full bg-white shadow-xs transition-transform duration-150 ${
          checked ? "translate-x-[16px]" : "translate-x-[2px]"
        }`}
      />
    </button>
  );
}

export function SegmentedControl<T extends string>({
  value,
  onChange,
  options,
  size = "md",
}: {
  value: T;
  onChange: (value: T) => void;
  options: Array<{ value: T; label: string; count?: number; icon?: ReactNode }>;
  size?: "sm" | "md";
}) {
  return (
    <div
      className="inline-flex items-center rounded-lg p-[2px]"
      style={{
        background: "var(--surface-inset)",
        border: "1px solid var(--border-hairline)",
      }}
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            onClick={() => onChange(opt.value)}
            className={`inline-flex items-center gap-1.5 rounded-[6px] font-medium transition-all duration-120 ${
              size === "sm" ? "px-2 py-0.5 text-[11px]" : "px-2.5 py-1 text-xs"
            } ${
              active
                ? "bg-white text-neutral-900 shadow-2xs dark:bg-neutral-800 dark:text-neutral-100"
                : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
            }`}
          >
            {opt.icon}
            <span>{opt.label}</span>
            {opt.count !== undefined && (
              <span
                className={`tabular-nums text-[10px] ${
                  active ? "opacity-70" : "opacity-55"
                }`}
              >
                {opt.count}
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}

export function CopyButton({
  text,
  label,
  copiedLabel,
  className = "",
}: {
  text: string;
  label?: string;
  copiedLabel?: string;
  className?: string;
}) {
  const [copied, setCopied] = useState(false);

  const handleCopy = async (e: React.MouseEvent) => {
    e.stopPropagation();
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // ignore clipboard errors
    }
  };

  return (
    <button
      type="button"
      onClick={(e) => void handleCopy(e)}
      className={`inline-flex items-center gap-1 rounded-md px-1.5 py-1 text-[11px] font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--hover-bg)] hover:text-[var(--ink-primary)] ${className}`}
      title={copied ? copiedLabel ?? "Copied" : label ?? "Copy"}
    >
      {copied ? (
        <Check className="h-3 w-3 text-emerald-500" />
      ) : (
        <Copy className="h-3 w-3" />
      )}
      {label && <span>{copied ? copiedLabel ?? "Copied" : label}</span>}
    </button>
  );
}

export function InsetGroup({
  title,
  action,
  children,
}: {
  title?: string;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="space-y-2">
      {(title || action) && (
        <div className="flex items-center justify-between px-1">
          {title && (
            <h3 className="text-[11px] font-semibold tracking-wide text-[var(--ink-muted)] uppercase">
              {title}
            </h3>
          )}
          {action}
        </div>
      )}
      <div className="mac-card mac-divider overflow-hidden rounded-xl">
        {children}
      </div>
    </section>
  );
}

export function InsetRow({
  label,
  hint,
  children,
  align = "center",
}: {
  label: string;
  hint?: string;
  children: ReactNode;
  align?: "center" | "start";
}) {
  return (
    <div
      className={`flex flex-col gap-1.5 px-4 py-3 sm:flex-row sm:justify-between sm:gap-6 ${
        align === "center" ? "sm:items-center" : "sm:items-start"
      }`}
    >
      <div className="shrink-0 sm:w-44">
        <div className="text-xs font-medium text-[var(--ink-primary)]">{label}</div>
        {hint && (
          <div className="mt-0.5 text-[11px] leading-snug text-[var(--ink-muted)]">
            {hint}
          </div>
        )}
      </div>
      <div className="min-w-0 flex-1">{children}</div>
    </div>
  );
}
