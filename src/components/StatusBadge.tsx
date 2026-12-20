import type { JobStatus } from "../types";
import { t, type Locale } from "../i18n";

const STATUS_META: Record<
  JobStatus,
  { dot: string; halo?: string; badge: string }
> = {
  running: {
    dot: "bg-emerald-500",
    halo: "bg-emerald-400/40 animate-ping",
    badge:
      "bg-emerald-500/10 text-emerald-700 dark:text-emerald-300 ring-1 ring-inset ring-emerald-500/20",
  },
  waiting: {
    dot: "bg-sky-500",
    badge:
      "bg-sky-500/10 text-sky-700 dark:text-sky-300 ring-1 ring-inset ring-sky-500/20",
  },
  failed: {
    dot: "bg-rose-500",
    badge:
      "bg-rose-500/10 text-rose-700 dark:text-rose-300 ring-1 ring-inset ring-rose-500/20",
  },
  disabled: {
    dot: "bg-neutral-400 dark:bg-neutral-500",
    badge:
      "bg-neutral-500/10 text-neutral-600 dark:text-neutral-400 ring-1 ring-inset ring-neutral-500/15",
  },
  notLoaded: {
    dot: "bg-amber-400",
    badge:
      "bg-amber-500/10 text-amber-700 dark:text-amber-300 ring-1 ring-inset ring-amber-500/20",
  },
  invalidConfig: {
    dot: "bg-rose-500",
    badge:
      "bg-rose-500/10 text-rose-700 dark:text-rose-300 ring-1 ring-inset ring-rose-500/25",
  },
};

export function StatusDot({
  status,
  pulse = false,
}: {
  status: JobStatus;
  pulse?: boolean;
}) {
  const meta = STATUS_META[status];
  return (
    <span className="relative inline-flex h-2 w-2 shrink-0 items-center justify-center">
      {pulse && meta.halo && (
        <span
          className={`absolute inline-flex h-full w-full rounded-full ${meta.halo}`}
        />
      )}
      <span className={`relative inline-block h-2 w-2 rounded-full ${meta.dot}`} />
    </span>
  );
}

export function StatusBadge({
  status,
  pid,
  lastExitCode,
  locale,
}: {
  status: JobStatus;
  pid?: number | null;
  lastExitCode?: number | null;
  locale: Locale;
}) {
  const meta = STATUS_META[status];
  let label = t(locale, status);
  if (status === "running" && pid) {
    label = `${label} · PID ${pid}`;
  } else if (
    status === "failed" &&
    lastExitCode !== null &&
    lastExitCode !== undefined
  ) {
    label = `${label} · exit ${lastExitCode}`;
  }

  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11px] font-medium tabular-nums ${meta.badge}`}
    >
      <StatusDot status={status} pulse={status === "running"} />
      {label}
    </span>
  );
}
