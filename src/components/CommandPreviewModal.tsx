import { AlertTriangle, CheckCircle2, Play, Terminal, X } from "lucide-react";
import type { ActionResult, CommandPreview } from "../types";
import { t, type Locale } from "../i18n";
import { CopyButton } from "./ui";

interface Props {
  locale: Locale;
  title?: string;
  preview: CommandPreview | null;
  customCommands?: string[];
  customSummary?: string;
  running: boolean;
  result: ActionResult | null;
  onConfirm: () => void;
  onClose: () => void;
}

export function CommandPreviewModal({
  locale,
  title,
  preview,
  customCommands,
  customSummary,
  running,
  result,
  onConfirm,
  onClose,
}: Props) {
  const commands = preview
    ? preview.steps.map((s) => s.display)
    : customCommands ?? [];
  const summary = preview
    ? locale === "zh"
      ? preview.summaryZh
      : preview.summaryEn
    : customSummary ?? "";

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-xs">
      <div
        className="w-full max-w-lg overflow-hidden rounded-2xl shadow-2xl"
        style={{
          background: "var(--surface-elevated)",
          border: "1px solid var(--border-strong)",
        }}
      >
        <div className="mac-hairline-b flex items-center justify-between px-5 py-3.5">
          <div className="flex items-center gap-2 text-[13px] font-semibold">
            <span className="flex h-6 w-6 items-center justify-center rounded-md bg-neutral-500/10 text-[var(--ink-secondary)]">
              <Terminal className="h-3.5 w-3.5" />
            </span>
            <span>{title ?? t(locale, "commandPreviewTitle")}</span>
          </div>
          <button
            onClick={onClose}
            className="rounded-md p-1 text-[var(--ink-muted)] transition hover:bg-[var(--hover-bg)] hover:text-[var(--ink-primary)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3.5 p-5">
          {summary && (
            <p className="text-[13px] leading-relaxed text-[var(--ink-secondary)]">
              {summary}
            </p>
          )}

          <div className="overflow-hidden rounded-xl border border-white/10 bg-[#0d0f13] text-neutral-200">
            <div className="flex items-center justify-between border-b border-white/8 px-3 py-1.5">
              <span className="text-[10px] font-medium tracking-wider text-neutral-500 uppercase">
                {t(locale, "commandPreviewHint")}
              </span>
              <CopyButton
                text={commands.join(" && ")}
                label={t(locale, "copy")}
                copiedLabel={t(locale, "copied")}
                className="text-neutral-400 hover:bg-white/10 hover:text-white"
              />
            </div>
            <pre className="overflow-x-auto p-3.5 font-mono text-[12px] leading-relaxed whitespace-pre-wrap break-all text-emerald-300">
              {commands.map((c, idx) => (
                <div key={idx}>
                  <span className="mr-2 select-none text-neutral-500">$</span>
                  <span>{c}</span>
                </div>
              ))}
            </pre>
          </div>

          {result && (
            <div
              className={`rounded-xl border p-3.5 text-xs ${
                result.ok
                  ? "border-emerald-500/25 bg-emerald-500/10 text-emerald-800 dark:text-emerald-200"
                  : "border-rose-500/25 bg-rose-500/10 text-rose-800 dark:text-rose-200"
              }`}
            >
              <div className="flex items-center gap-1.5 font-semibold">
                {result.ok ? (
                  <CheckCircle2 className="h-4 w-4 text-emerald-500" />
                ) : (
                  <AlertTriangle className="h-4 w-4 text-rose-500" />
                )}
                <span className="tabular-nums">
                  {result.ok
                    ? t(locale, "actionSucceeded")
                    : `${t(locale, "actionFailed")}${result.exitCode !== null ? ` · exit ${result.exitCode}` : ""}`}
                </span>
              </div>
              {(locale === "zh" ? result.explanationZh : result.explanationEn) && (
                <p className="mt-1.5 leading-relaxed opacity-90">
                  {locale === "zh" ? result.explanationZh : result.explanationEn}
                </p>
              )}
              {result.stderr && (
                <pre className="mt-2 max-h-36 overflow-auto rounded-lg bg-black/20 p-2.5 font-mono text-[11px] whitespace-pre-wrap break-all">
                  {result.stderr}
                </pre>
              )}
              {result.stdout && (
                <pre className="mt-2 max-h-36 overflow-auto rounded-lg bg-black/15 p-2.5 font-mono text-[11px] whitespace-pre-wrap break-all">
                  {result.stdout}
                </pre>
              )}
            </div>
          )}
        </div>

        <div
          className="mac-hairline-t flex items-center justify-end gap-2 px-5 py-3"
          style={{ background: "var(--surface-inset)" }}
        >
          <button
            onClick={onClose}
            className="mac-btn rounded-lg px-3 py-1.5 text-xs font-medium"
          >
            {result ? t(locale, "close") : t(locale, "cancel")}
          </button>
          {!result && (
            <button
              onClick={onConfirm}
              disabled={running}
              className="mac-btn-primary inline-flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-medium disabled:opacity-50"
            >
              <Play className="h-3 w-3" />
              {running ? t(locale, "runningCommand") : t(locale, "runCommand")}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
