import {
  AlertCircle,
  AlertTriangle,
  ArrowUpRight,
  CheckCircle2,
  RefreshCw,
  ShieldCheck,
  Stethoscope,
  Wrench,
} from "lucide-react";
import type { DoctorIssue } from "../types";
import { t, type Locale } from "../i18n";
import { splitJobLabel } from "../utils";

interface Props {
  issues: DoctorIssue[];
  totalJobs: number;
  loading: boolean;
  locale: Locale;
  onRescan: () => void;
  onSelectJob: (label: string) => void;
  onTriggerFix: (issue: DoctorIssue) => void;
}

export function DoctorView({
  issues,
  totalJobs,
  loading,
  locale,
  onRescan,
  onSelectJob,
  onTriggerFix,
}: Props) {
  const errCount = issues.filter((i) => i.severity === "error").length;
  const warnCount = issues.filter((i) => i.severity === "warning").length;
  const affectedLabels = new Set(issues.map((i) => i.label));
  const healthyCount = Math.max(0, totalJobs - affectedLabels.size);

  return (
    <div className="flex h-full flex-col">
      {/* Aligned 48px macOS Toolbar */}
      <div
        data-tauri-drag-region
        className="mac-hairline-b flex h-12 shrink-0 items-center justify-between px-5"
      >
        <div className="flex items-center gap-2 text-[13px] font-semibold">
          <Stethoscope className="h-4 w-4 text-[var(--ink-secondary)]" />
          <span>{t(locale, "doctor")}</span>
        </div>

        <button
          onClick={onRescan}
          disabled={loading}
          className="mac-btn inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-xs font-medium disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          {t(locale, "doctorRescan")}
        </button>
      </div>

      <div className="flex-1 overflow-auto p-6">
        <div className="mx-auto max-w-4xl space-y-5">
          {/* 3-Metric Health Summary Bar */}
          <div className="mac-card grid grid-cols-3 overflow-hidden rounded-xl">
            <div
              className="border-r px-4 py-3.5"
              style={{ borderColor: "var(--border-hairline)" }}
            >
              <div className="text-[11px] font-medium text-[var(--ink-muted)]">
                {locale === "zh" ? "健康任务" : "Healthy Jobs"}
              </div>
              <div className="mt-1 font-mono text-xl font-semibold text-emerald-600 tabular-nums dark:text-emerald-400">
                {healthyCount}
                <span className="ml-1 text-xs font-normal text-[var(--ink-muted)]">
                  / {totalJobs}
                </span>
              </div>
            </div>
            <div
              className="border-r px-4 py-3.5"
              style={{ borderColor: "var(--border-hairline)" }}
            >
              <div className="text-[11px] font-medium text-[var(--ink-muted)]">
                {t(locale, "doctorErrors")}
              </div>
              <div
                className={`mt-1 font-mono text-xl font-semibold tabular-nums ${
                  errCount > 0
                    ? "text-rose-600 dark:text-rose-400"
                    : "text-[var(--ink-primary)]"
                }`}
              >
                {errCount}
              </div>
            </div>
            <div className="px-4 py-3.5">
              <div className="text-[11px] font-medium text-[var(--ink-muted)]">
                {t(locale, "doctorWarnings")}
              </div>
              <div
                className={`mt-1 font-mono text-xl font-semibold tabular-nums ${
                  warnCount > 0
                    ? "text-amber-600 dark:text-amber-400"
                    : "text-[var(--ink-primary)]"
                }`}
              >
                {warnCount}
              </div>
            </div>
          </div>

          {issues.length === 0 ? (
            <div className="mac-card flex flex-col items-center justify-center rounded-2xl py-16 text-center">
              <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-emerald-500/12 text-emerald-500">
                <ShieldCheck className="h-6 w-6" />
              </div>
              <h2 className="mt-3.5 text-sm font-semibold">
                {locale === "zh" ? "全部检查通过" : "Everything Looks Healthy"}
              </h2>
              <p className="mt-1 max-w-sm text-xs text-[var(--ink-secondary)]">
                {t(locale, "doctorAllHealthy")}
              </p>
            </div>
          ) : (
            <div className="space-y-2.5">
              {issues.map((issue) => {
                const isErr = issue.severity === "error";
                const parsed = splitJobLabel(issue.label);
                return (
                  <div
                    key={issue.id}
                    className="mac-card overflow-hidden rounded-xl p-4 transition-colors"
                  >
                    <div className="flex flex-wrap items-start justify-between gap-4">
                      <div className="flex min-w-0 flex-1 items-start gap-3">
                        <div
                          className={`mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-lg ${
                            isErr
                              ? "bg-rose-500/12 text-rose-500"
                              : "bg-amber-500/12 text-amber-500"
                          }`}
                        >
                          {isErr ? (
                            <AlertCircle className="h-4 w-4" />
                          ) : (
                            <AlertTriangle className="h-4 w-4" />
                          )}
                        </div>

                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-[13px] font-semibold">
                              {locale === "zh" ? issue.titleZh : issue.titleEn}
                            </span>
                            <span
                              className="rounded px-1.5 py-0.5 font-mono text-[10px] text-[var(--ink-muted)]"
                              style={{
                                background: "var(--surface-inset)",
                                border: "1px solid var(--border-hairline)",
                              }}
                            >
                              {issue.code}
                            </span>
                          </div>

                          <button
                            onClick={() => onSelectJob(issue.label)}
                            className="mt-1 inline-flex items-center gap-1 text-xs font-medium text-blue-600 hover:underline dark:text-blue-400"
                          >
                            <span>{parsed.name}</span>
                            {parsed.namespace && (
                              <span className="font-mono text-[11px] opacity-60">
                                ({issue.label})
                              </span>
                            )}
                            <ArrowUpRight className="h-3 w-3" />
                          </button>

                          <p className="mt-1.5 text-xs leading-relaxed text-[var(--ink-secondary)]">
                            {locale === "zh" ? issue.detailZh : issue.detailEn}
                          </p>

                          {issue.fix && (
                            <div className="mt-2.5 inline-block max-w-full overflow-x-auto rounded-lg bg-[#0d0f13] px-3 py-1.5 font-mono text-[11px] text-emerald-300">
                              <span className="mr-1.5 select-none text-neutral-500">
                                $
                              </span>
                              {issue.fix.previewCommand}
                            </div>
                          )}
                        </div>
                      </div>

                      {issue.fix && (
                        <button
                          onClick={() => onTriggerFix(issue)}
                          className="mac-btn-primary inline-flex shrink-0 items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium"
                        >
                          <Wrench className="h-3.5 w-3.5" />
                          {locale === "zh" ? issue.fix.labelZh : issue.fix.labelEn}
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}

              <div className="flex items-center gap-1.5 pt-2 text-[11px] text-[var(--ink-muted)]">
                <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />
                <span>
                  {locale === "zh"
                    ? "所有修复动作执行前均会弹出确认框，修改 plist 前自动备份。"
                    : "Every fix prompts for confirmation first and backs up plists automatically."}
                </span>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
