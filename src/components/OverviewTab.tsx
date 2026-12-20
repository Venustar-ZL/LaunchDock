import { useState } from "react";
import {
  AlertCircle,
  AlertTriangle,
  ArrowUpRight,
  ChevronDown,
  ChevronRight,
  Clock,
  ExternalLink,
  FileCode2,
  FileText,
  FolderOpen,
  Terminal,
  Wrench,
} from "lucide-react";
import { api } from "../api";
import type { DoctorIssue, JobDetail } from "../types";
import { t, type Locale } from "../i18n";
import { formatCommandLine, shortenHomePath } from "../utils";
import { CopyButton, InsetGroup, InsetRow } from "./ui";

interface Props {
  detail: JobDetail;
  locale: Locale;
  onTriggerFix: (issue: DoctorIssue) => void;
  onOpenLogs: () => void;
}

export function OverviewTab({ detail, locale, onTriggerFix, onOpenLogs }: Props) {
  const [showArgs, setShowArgs] = useState(false);
  const [showRawLaunchctl, setShowRawLaunchctl] = useState(false);
  const [showRawPlist, setShowRawPlist] = useState(false);

  const { summary, config, runtime, doctorIssues } = detail;
  const scheduleText = locale === "zh" ? summary.schedule.zh : summary.schedule.en;
  const nextRunText =
    locale === "zh"
      ? summary.schedule.nextRunDisplayZh
      : summary.schedule.nextRunDisplayEn;

  // Focused diagnostic layout for invalid/empty/corrupt plist files (no sparse empty grids)
  if (summary.status === "invalidConfig") {
    return (
      <div className="space-y-5 pb-6">
        <div className="mac-card overflow-hidden rounded-2xl">
          <div className="flex flex-col gap-4 p-5 sm:flex-row sm:items-start sm:justify-between">
            <div className="flex items-start gap-3.5">
              <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-rose-500/12 text-rose-500">
                <AlertCircle className="h-5 w-5" />
              </div>
              <div className="space-y-1">
                <h2 className="text-[14px] font-semibold">
                  {locale === "zh"
                    ? "该 Plist 配置无效或缺少必需字段"
                    : "This Plist is invalid or missing required keys"}
                </h2>
                <p className="font-mono text-xs text-rose-600 dark:text-rose-400">
                  {summary.parseError}
                </p>
                <p className="pt-1 text-xs leading-relaxed text-[var(--ink-secondary)]">
                  {locale === "zh"
                    ? "launchd 不会加载缺少 Label 或存在 XML 语法错误的文件。如果是已卸载应用遗留的空占位文件（如旧版 Google Keystone），可在 Finder 中核对后安全清理。"
                    : "launchd ignores files missing a Label or containing XML syntax errors. If this is a leftover stub from an uninstalled app (such as legacy Google Keystone), verify it in Finder."}
                </p>
              </div>
            </div>
            <div className="flex shrink-0 items-center gap-2">
              <button
                onClick={() => void api.revealInFinder(summary.plistPath)}
                className="mac-btn inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium"
              >
                <FolderOpen className="h-3.5 w-3.5" />
                {t(locale, "revealFinder")}
              </button>
              <button
                onClick={() => void api.openInDefaultEditor(summary.plistPath)}
                className="mac-btn-primary inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium"
              >
                <ExternalLink className="h-3.5 w-3.5" />
                {t(locale, "openExternal")}
              </button>
            </div>
          </div>

          {detail.rawPlistPreview && (
            <div className="border-t border-white/10 bg-[#0d0f13]">
              <div className="flex items-center justify-between border-b border-white/8 px-4 py-2 text-[11px] text-neutral-400">
                <span className="inline-flex items-center gap-1.5 font-mono">
                  <FileCode2 className="h-3.5 w-3.5" />
                  {summary.fileName}
                </span>
                <CopyButton
                  text={detail.rawPlistPreview}
                  label={t(locale, "copy")}
                  copiedLabel={t(locale, "copied")}
                  className="text-neutral-400 hover:bg-white/10 hover:text-white"
                />
              </div>
              <NumberedCodeBlock code={detail.rawPlistPreview} />
            </div>
          )}
        </div>
      </div>
    );
  }

  const commandLine = config
    ? formatCommandLine(config.program, config.programArguments)
    : "";

  const exitValue = runtime?.lastExit
    ? runtime.lastExit.code !== null
      ? String(runtime.lastExit.code)
      : runtime.lastExit.raw
    : summary.lastExitRaw ?? "—";

  const exitIsError =
    runtime?.lastExit?.isError ??
    (summary.lastExitCode !== null &&
      summary.lastExitCode !== 0 &&
      summary.lastExitCode !== -15);

  const hasConfigDetails =
    Boolean(config?.workingDirectory) ||
    Boolean(config?.standardOutPath) ||
    Boolean(config?.standardErrorPath) ||
    Boolean(config?.watchPaths.length) ||
    Boolean(runtime?.loadedPath) ||
    Boolean(runtime?.properties.length);

  return (
    <div className="space-y-5 pb-8">
      {/* 4-Column Unified Telemetry Bar */}
      <div className="mac-card grid grid-cols-2 overflow-hidden rounded-xl sm:grid-cols-4">
        <TelemetryCell
          label={t(locale, "launchdState")}
          value={
            runtime?.state ??
            (summary.loaded ? "loaded" : summary.disabled ? "disabled" : "not loaded")
          }
          sub={runtime?.jobState ?? undefined}
          accent={
            summary.status === "running"
              ? "emerald"
              : summary.status === "failed"
              ? "rose"
              : "default"
          }
        />
        <TelemetryCell
          label={t(locale, "pid")}
          value={summary.pid ? String(summary.pid) : "—"}
          sub={
            summary.pid
              ? locale === "zh"
                ? "活跃进程"
                : "Active process"
              : locale === "zh"
              ? "当前未驻留"
              : "Idle"
          }
          mono
        />
        <TelemetryCell
          label={t(locale, "runs")}
          value={runtime?.runs !== null && runtime?.runs !== undefined ? String(runtime.runs) : "—"}
          sub={
            runtime?.runIntervalSecs
              ? `${runtime.runIntervalSecs}s interval`
              : undefined
          }
          mono
        />
        <TelemetryCell
          label={t(locale, "lastExit")}
          value={exitValue}
          sub={
            runtime?.lastExit
              ? locale === "zh"
                ? runtime.lastExit.code === 0
                  ? "正常退出"
                  : runtime.lastExit.isError
                  ? "异常退出"
                  : "未退出"
                : runtime.lastExit.code === 0
                ? "Clean exit"
                : runtime.lastExit.isError
                ? "Error exit"
                : "Not exited"
              : undefined
          }
          accent={exitIsError ? "rose" : "default"}
          mono
        />
      </div>

      {/* Detailed exit code explanation banner when failed */}
      {runtime?.lastExit?.isError && (
        <div className="flex items-start gap-3 rounded-xl border border-rose-500/20 bg-rose-500/[0.07] px-4 py-3 text-xs text-rose-800 dark:text-rose-200">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-rose-500" />
          <div className="leading-relaxed">
            <span className="font-semibold">{t(locale, "lastExit")}: </span>
            {locale === "zh" ? runtime.lastExit.zh : runtime.lastExit.en}
          </div>
        </div>
      )}

      {/* Per-job Doctor Alerts */}
      {doctorIssues.length > 0 && (
        <div className="space-y-2">
          {doctorIssues.map((issue) => {
            const isErr = issue.severity === "error";
            return (
              <div
                key={issue.id}
                className={`flex flex-wrap items-center justify-between gap-3 rounded-xl border px-4 py-3 ${
                  isErr
                    ? "border-rose-500/25 bg-rose-500/[0.06]"
                    : "border-amber-500/25 bg-amber-500/[0.06]"
                }`}
              >
                <div className="flex items-start gap-3">
                  {isErr ? (
                    <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-rose-500" />
                  ) : (
                    <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-500" />
                  )}
                  <div className="space-y-0.5">
                    <div className="text-xs font-semibold text-[var(--ink-primary)]">
                      {locale === "zh" ? issue.titleZh : issue.titleEn}
                    </div>
                    <div className="text-xs text-[var(--ink-secondary)]">
                      {locale === "zh" ? issue.detailZh : issue.detailEn}
                    </div>
                  </div>
                </div>
                {issue.fix && (
                  <button
                    onClick={() => onTriggerFix(issue)}
                    className="mac-btn-primary inline-flex shrink-0 items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium"
                  >
                    <Wrench className="h-3 w-3" />
                    {locale === "zh" ? issue.fix.labelZh : issue.fix.labelEn}
                  </button>
                )}
              </div>
            );
          })}
        </div>
      )}

      {/* Schedule & Command Unified Card */}
      <div className="mac-card mac-divider overflow-hidden rounded-xl">
        {/* Schedule */}
        <div className="p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-[11px] font-semibold tracking-wide text-[var(--ink-muted)] uppercase">
              <Clock className="h-3.5 w-3.5" />
              <span>{t(locale, "schedule")}</span>
            </div>
            {summary.schedule.triggers.length > 0 && (
              <div className="flex flex-wrap gap-1.5">
                {summary.schedule.triggers.map((trig) => (
                  <span
                    key={trig}
                    className="rounded-md px-2 py-0.5 font-mono text-[10.5px] text-[var(--ink-secondary)]"
                    style={{
                      background: "var(--surface-inset)",
                      border: "1px solid var(--border-hairline)",
                    }}
                  >
                    {trig}
                  </span>
                ))}
              </div>
            )}
          </div>

          <div className="mt-2 flex flex-wrap items-baseline justify-between gap-2">
            <p className="text-[14px] font-medium text-[var(--ink-primary)]">
              {scheduleText}
            </p>
            {nextRunText && (
              <span className="inline-flex items-center gap-1.5 rounded-full bg-blue-500/10 px-2.5 py-0.5 text-[11px] font-medium text-blue-600 tabular-nums dark:text-blue-400">
                <span>{t(locale, "nextRun")}:</span>
                <span className="font-mono">{nextRunText}</span>
              </span>
            )}
          </div>
        </div>

        {/* Command Line */}
        {config && commandLine && (
          <div className="p-4">
            <div className="mb-2 flex items-center justify-between">
              <div className="flex items-center gap-2 text-[11px] font-semibold tracking-wide text-[var(--ink-muted)] uppercase">
                <Terminal className="h-3.5 w-3.5" />
                <span>{t(locale, "programAndArgs")}</span>
              </div>
              <div className="flex items-center gap-1">
                {config.programArguments.length > 1 && (
                  <button
                    onClick={() => setShowArgs((v) => !v)}
                    className="rounded-md px-2 py-0.5 text-[11px] text-[var(--ink-secondary)] transition hover:bg-[var(--hover-bg)] hover:text-[var(--ink-primary)]"
                  >
                    {showArgs
                      ? locale === "zh"
                        ? "收起参数"
                        : "Hide args"
                      : locale === "zh"
                      ? `展开 ${config.programArguments.length} 个参数`
                      : `${config.programArguments.length} args`}
                  </button>
                )}
                <CopyButton
                  text={commandLine}
                  label={t(locale, "copy")}
                  copiedLabel={t(locale, "copied")}
                />
              </div>
            </div>

            <div className="overflow-x-auto rounded-lg border border-white/8 bg-[#0d0f13] px-3.5 py-2.5 font-mono text-[12px] leading-relaxed text-neutral-100">
              <span className="mr-2 select-none text-emerald-400">$</span>
              <span className="break-all">{commandLine}</span>
            </div>

            {showArgs && config.programArguments.length > 0 && (
              <div className="mt-2.5 overflow-hidden rounded-lg border border-[var(--border-hairline)]">
                {config.programArguments.map((arg, idx) => (
                  <div
                    key={idx}
                    className="flex items-baseline gap-3 border-b border-[var(--border-hairline)] px-3 py-1.5 font-mono text-[11.5px] last:border-0"
                    style={{
                      background:
                        idx % 2 === 0 ? "var(--surface-inset)" : "transparent",
                    }}
                  >
                    <span className="w-6 shrink-0 text-right text-[10.5px] text-[var(--ink-muted)] tabular-nums">
                      {idx}
                    </span>
                    <span className="break-all text-[var(--ink-primary)]">{arg}</span>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </div>

      {/* Grouped Configuration Details */}
      {config && hasConfigDetails && (
        <InsetGroup title={locale === "zh" ? "配置与路径" : "Configuration & Paths"}>
          {config.workingDirectory && (
            <InsetRow label={t(locale, "workingDir")}>
              <span
                className="font-mono text-xs break-all text-[var(--ink-secondary)]"
                title={config.workingDirectory}
              >
                {shortenHomePath(config.workingDirectory)}
              </span>
            </InsetRow>
          )}

          {config.standardOutPath && (
            <InsetRow label="StandardOutPath">
              <div className="flex items-center justify-between gap-2">
                <span
                  className="truncate font-mono text-xs text-[var(--ink-secondary)]"
                  title={config.standardOutPath}
                >
                  {shortenHomePath(config.standardOutPath)}
                </span>
                <button
                  onClick={onOpenLogs}
                  className="inline-flex shrink-0 items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium text-blue-600 transition hover:bg-blue-500/10 dark:text-blue-400"
                >
                  <FileText className="h-3 w-3" />
                  {t(locale, "logs")}
                  <ArrowUpRight className="h-3 w-3" />
                </button>
              </div>
            </InsetRow>
          )}

          {config.standardErrorPath && !detail.sameLogStream && (
            <InsetRow label="StandardErrorPath">
              <div className="flex items-center justify-between gap-2">
                <span
                  className="truncate font-mono text-xs text-[var(--ink-secondary)]"
                  title={config.standardErrorPath}
                >
                  {shortenHomePath(config.standardErrorPath)}
                </span>
                <button
                  onClick={onOpenLogs}
                  className="inline-flex shrink-0 items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium text-blue-600 transition hover:bg-blue-500/10 dark:text-blue-400"
                >
                  <FileText className="h-3 w-3" />
                  {t(locale, "logs")}
                  <ArrowUpRight className="h-3 w-3" />
                </button>
              </div>
            </InsetRow>
          )}

          {config.watchPaths.length > 0 && (
            <InsetRow label="WatchPaths" align="start">
              <div className="space-y-1">
                {config.watchPaths.map((p, idx) => (
                  <div
                    key={idx}
                    className="font-mono text-xs break-all text-[var(--ink-secondary)]"
                    title={p}
                  >
                    {shortenHomePath(p)}
                  </div>
                ))}
              </div>
            </InsetRow>
          )}

          {runtime?.loadedPath && runtime.loadedPath !== summary.plistPath && (
            <InsetRow label={t(locale, "loadedPath")}>
              <span className="font-mono text-xs break-all text-amber-600 dark:text-amber-400">
                {shortenHomePath(runtime.loadedPath)}
              </span>
            </InsetRow>
          )}

          {runtime && runtime.properties.length > 0 && (
            <InsetRow label={t(locale, "properties")}>
              <div className="flex flex-wrap gap-1.5">
                {runtime.properties.map((p) => {
                  const isPenalty = p.toLowerCase() === "penalty box";
                  return (
                    <span
                      key={p}
                      className={`rounded-md px-2 py-0.5 font-mono text-[10.5px] ${
                        isPenalty
                          ? "bg-rose-500/15 font-semibold text-rose-600 dark:text-rose-300"
                          : "text-[var(--ink-secondary)]"
                      }`}
                      style={
                        isPenalty
                          ? undefined
                          : {
                              background: "var(--surface-inset)",
                              border: "1px solid var(--border-hairline)",
                            }
                      }
                    >
                      {p}
                    </span>
                  );
                })}
              </div>
            </InsetRow>
          )}
        </InsetGroup>
      )}

      {/* Environment Variables */}
      {config && config.environmentVariables.length > 0 && (
        <InsetGroup title={t(locale, "envVars")}>
          {config.environmentVariables.map((env) => (
            <InsetRow key={env.key} label={env.key}>
              <div className="flex items-center justify-between gap-2">
                <span className="font-mono text-xs break-all text-[var(--ink-secondary)]">
                  {env.value}
                </span>
                <CopyButton text={`${env.key}=${env.value}`} />
              </div>
            </InsetRow>
          ))}
        </InsetGroup>
      )}

      {/* Collapsible Raw Inspection Drawers */}
      <div className="space-y-2">
        {runtime?.rawOutput && (
          <div className="mac-card overflow-hidden rounded-xl">
            <button
              onClick={() => setShowRawLaunchctl((v) => !v)}
              className="flex w-full items-center justify-between px-4 py-2.5 text-xs font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--hover-bg)] hover:text-[var(--ink-primary)]"
            >
              <span className="inline-flex items-center gap-2">
                <Terminal className="h-3.5 w-3.5 opacity-70" />
                {t(locale, "rawLaunchctl")}
              </span>
              {showRawLaunchctl ? (
                <ChevronDown className="h-4 w-4 opacity-60" />
              ) : (
                <ChevronRight className="h-4 w-4 opacity-60" />
              )}
            </button>
            {showRawLaunchctl && (
              <div className="border-t border-white/10 bg-[#0d0f13]">
                <NumberedCodeBlock code={runtime.rawOutput} maxHeight="max-h-80" />
              </div>
            )}
          </div>
        )}

        {detail.rawPlistPreview && (
          <div className="mac-card overflow-hidden rounded-xl">
            <button
              onClick={() => setShowRawPlist((v) => !v)}
              className="flex w-full items-center justify-between px-4 py-2.5 text-xs font-medium text-[var(--ink-secondary)] transition hover:bg-[var(--hover-bg)] hover:text-[var(--ink-primary)]"
            >
              <span className="inline-flex items-center gap-2">
                <FileCode2 className="h-3.5 w-3.5 opacity-70" />
                {t(locale, "rawPlist")}
              </span>
              {showRawPlist ? (
                <ChevronDown className="h-4 w-4 opacity-60" />
              ) : (
                <ChevronRight className="h-4 w-4 opacity-60" />
              )}
            </button>
            {showRawPlist && (
              <div className="border-t border-white/10 bg-[#0d0f13]">
                <NumberedCodeBlock code={detail.rawPlistPreview} maxHeight="max-h-80" />
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

function TelemetryCell({
  label,
  value,
  sub,
  mono,
  accent = "default",
}: {
  label: string;
  value: string;
  sub?: string;
  mono?: boolean;
  accent?: "default" | "emerald" | "rose";
}) {
  const valueColor =
    accent === "emerald"
      ? "text-emerald-600 dark:text-emerald-400"
      : accent === "rose"
      ? "text-rose-600 dark:text-rose-400"
      : "text-[var(--ink-primary)]";

  return (
    <div
      className="border-b px-4 py-3 sm:border-r sm:border-b-0 sm:last:border-r-0"
      style={{ borderColor: "var(--border-hairline)" }}
    >
      <div className="text-[11px] font-medium text-[var(--ink-muted)]">{label}</div>
      <div
        className={`mt-1 truncate text-[15px] font-semibold tabular-nums ${valueColor} ${
          mono ? "font-mono" : ""
        }`}
      >
        {value}
      </div>
      {sub && (
        <div className="mt-0.5 truncate text-[11px] text-[var(--ink-muted)]">
          {sub}
        </div>
      )}
    </div>
  );
}

function NumberedCodeBlock({
  code,
  maxHeight = "max-h-96",
}: {
  code: string;
  maxHeight?: string;
}) {
  const lines = code.replace(/\n$/, "").split("\n");
  return (
    <div className={`${maxHeight} overflow-auto py-3 font-mono text-[11.5px] leading-[1.6] text-neutral-200`}>
      {lines.map((line, i) => (
        <div key={i} className="flex px-4 hover:bg-white/[0.03]">
          <span className="w-8 shrink-0 pr-3 text-right select-none text-neutral-600 tabular-nums">
            {i + 1}
          </span>
          <span className="whitespace-pre-wrap break-all">{line || " "}</span>
        </div>
      ))}
    </div>
  );
}
