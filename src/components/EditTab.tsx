import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  ArchiveRestore,
  CheckCircle2,
  ExternalLink,
  FileDiff,
  FolderOpen,
  History,
  Plus,
  RotateCcw,
  Save,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import { api, errorMessage } from "../api";
import type {
  BackupEntry,
  CalendarIntervalEntry,
  EditableJobConfig,
  JobDetail,
  KeepAliveSetting,
  PlistDiffPreview,
} from "../types";
import { t, type Locale } from "../i18n";
import { shortenHomePath } from "../utils";
import { InsetGroup, InsetRow, MacSwitch } from "./ui";

interface Props {
  detail: JobDetail;
  locale: Locale;
  onSaved: () => void;
}

const INTERVAL_PRESETS = [
  { secs: 60, zh: "1m", en: "1m" },
  { secs: 300, zh: "5m", en: "5m" },
  { secs: 900, zh: "15m", en: "15m" },
  { secs: 3600, zh: "1h", en: "1h" },
  { secs: 86400, zh: "1d", en: "1d" },
];

const WEEKDAYS = [
  { val: 1, zh: "一", en: "Mon" },
  { val: 2, zh: "二", en: "Tue" },
  { val: 3, zh: "三", en: "Wed" },
  { val: 4, zh: "四", en: "Thu" },
  { val: 5, zh: "五", en: "Fri" },
  { val: 6, zh: "六", en: "Sat" },
  { val: 0, zh: "日", en: "Sun" },
];

export function EditTab({ detail, locale, onSaved }: Props) {
  const [draft, setDraft] = useState<EditableJobConfig | null>(detail.config);
  const [diffPreview, setDiffPreview] = useState<PlistDiffPreview | null>(null);
  const [reloadOnSave, setReloadOnSave] = useState(detail.summary.loaded);
  const [saving, setSaving] = useState(false);
  const [statusMsg, setStatusMsg] = useState<{ ok: boolean; text: string } | null>(
    null
  );
  const [backups, setBackups] = useState<BackupEntry[]>([]);
  const [showBackups, setShowBackups] = useState(false);

  const label = detail.summary.label;

  useEffect(() => {
    setDraft(detail.config ? structuredClone(detail.config) : null);
    setReloadOnSave(detail.summary.loaded);
    setDiffPreview(null);
    setStatusMsg(null);
    void api.listJobBackups(label).then(setBackups).catch(() => setBackups([]));
  }, [label, detail.summary.plistPath]);

  if (!draft) {
    return (
      <div className="mac-card flex flex-col items-center justify-center rounded-2xl p-10 text-center">
        <p className="text-xs font-medium text-[var(--ink-secondary)]">
          {detail.summary.parseError ?? t(locale, "invalidConfig")}
        </p>
        <p className="mt-1 text-xs text-[var(--ink-muted)]">
          {locale === "zh"
            ? "语法损坏的文件无法使用表单编辑，请使用外部编辑器修复后再刷新。"
            : "Syntax-corrupted files cannot be edited via the form. Fix in an external editor and refresh."}
        </p>
        <button
          onClick={() => void api.openInDefaultEditor(detail.summary.plistPath)}
          className="mac-btn-primary mt-4 inline-flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-medium"
        >
          <ExternalLink className="h-3.5 w-3.5" />
          {t(locale, "openExternal")}
        </button>
      </div>
    );
  }

  const pickPath = async (
    directory: boolean,
    onPicked: (path: string) => void
  ) => {
    try {
      const selected = await open({ directory, multiple: false });
      if (typeof selected === "string" && selected) {
        onPicked(selected);
      }
    } catch {
      // dialog canceled
    }
  };

  const handlePreviewDiff = async () => {
    setStatusMsg(null);
    try {
      const preview = await api.previewJobSave(label, draft);
      setDiffPreview(preview);
    } catch (e) {
      setStatusMsg({ ok: false, text: errorMessage(e) });
    }
  };

  const handleConfirmSave = async () => {
    setSaving(true);
    setStatusMsg(null);
    try {
      const res = await api.saveJobConfig(label, draft, reloadOnSave);
      setDiffPreview(null);
      const reloadNote = res.reloadResult
        ? res.reloadResult.ok
          ? locale === "zh"
            ? "并已重新加载。"
            : "and reloaded."
          : `Reload warning: ${res.reloadResult.stderr}`
        : "";
      setStatusMsg({
        ok: true,
        text:
          locale === "zh"
            ? `已自动备份并保存配置 ${reloadNote}`
            : `Backed up and saved ${reloadNote}`,
      });
      const updatedBackups = await api.listJobBackups(label);
      setBackups(updatedBackups);
      onSaved();
    } catch (e) {
      setStatusMsg({ ok: false, text: errorMessage(e) });
    } finally {
      setSaving(false);
    }
  };

  const handleRestore = async (backupName: string) => {
    setSaving(true);
    setStatusMsg(null);
    try {
      await api.restoreJobBackup(label, backupName, detail.summary.loaded);
      setStatusMsg({
        ok: true,
        text:
          locale === "zh"
            ? `已恢复备份 ${backupName}`
            : `Restored backup ${backupName}`,
      });
      onSaved();
    } catch (e) {
      setStatusMsg({ ok: false, text: errorMessage(e) });
    } finally {
      setSaving(false);
    }
  };

  const updateCalendar = (
    idx: number,
    field: keyof CalendarIntervalEntry,
    value: number | null
  ) => {
    const next = [...draft.startCalendarIntervals];
    next[idx] = { ...next[idx], [field]: value };
    setDraft({ ...draft, startCalendarIntervals: next });
  };

  return (
    <div className="space-y-5 pb-10">
      {/* Top Save Bar */}
      <div className="mac-card flex flex-wrap items-center justify-between gap-3 rounded-xl px-4 py-2.5">
        <div className="flex items-center gap-2 text-xs text-[var(--ink-secondary)]">
          <ShieldCheck className="h-4 w-4 shrink-0 text-emerald-500" />
          <span>
            {locale === "zh"
              ? "未知 plist 键原样保留，保存前自动预览 Diff 并备份原文件"
              : "Unknown keys preserved losslessly; diff preview & automatic backup on every save"}
          </span>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={() => setShowBackups((v) => !v)}
            className="mac-btn inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium"
          >
            <History className="h-3.5 w-3.5 opacity-70" />
            <span>{t(locale, "backupsTitle")}</span>
            <span className="font-mono text-[10.5px] opacity-60 tabular-nums">
              {backups.length}
            </span>
          </button>
          <button
            onClick={() =>
              setDraft(detail.config ? structuredClone(detail.config) : null)
            }
            className="mac-btn inline-flex items-center gap-1 rounded-lg px-2.5 py-1.5 text-xs font-medium"
          >
            <RotateCcw className="h-3.5 w-3.5 opacity-70" />
            {t(locale, "resetForm")}
          </button>
          <button
            onClick={() => void handlePreviewDiff()}
            className="mac-btn-primary inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium"
          >
            <FileDiff className="h-3.5 w-3.5" />
            {t(locale, "saveAndPreviewDiff")}
          </button>
        </div>
      </div>

      {statusMsg && (
        <div
          className={`flex items-center gap-2 rounded-xl border px-4 py-2.5 text-xs ${
            statusMsg.ok
              ? "border-emerald-500/25 bg-emerald-500/10 text-emerald-700 dark:text-emerald-200"
              : "border-rose-500/25 bg-rose-500/10 text-rose-700 dark:text-rose-200"
          }`}
        >
          <CheckCircle2 className="h-4 w-4 shrink-0" />
          <span>{statusMsg.text}</span>
        </div>
      )}

      {draft.isBinaryPlist && (
        <div className="rounded-xl border border-amber-500/25 bg-amber-500/10 px-4 py-2.5 text-xs text-amber-800 dark:text-amber-200">
          {t(locale, "binaryNotice")}
        </div>
      )}

      {/* Backups Drawer */}
      {showBackups && (
        <InsetGroup
          title={t(locale, "backupsTitle")}
          action={
            <button
              onClick={() => setShowBackups(false)}
              className="rounded p-1 text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          }
        >
          {backups.length === 0 ? (
            <div className="px-4 py-5 text-center text-xs text-[var(--ink-muted)]">
              {t(locale, "noBackups")}
            </div>
          ) : (
            backups.map((b) => (
              <div
                key={b.fileName}
                className="flex items-center justify-between px-4 py-2.5 text-xs"
              >
                <div>
                  <div className="font-mono text-[11.5px]">{b.fileName}</div>
                  <div className="mt-0.5 text-[11px] text-[var(--ink-muted)] tabular-nums">
                    {b.createdAt} · {b.sizeBytes} B
                  </div>
                </div>
                <button
                  disabled={saving}
                  onClick={() => void handleRestore(b.fileName)}
                  className="mac-btn inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-[11px] font-medium"
                >
                  <ArchiveRestore className="h-3 w-3" />
                  {t(locale, "restore")}
                </button>
              </div>
            ))
          )}
        </InsetGroup>
      )}

      {/* Preserved Unknown Keys */}
      {draft.unknownKeys.length > 0 && (
        <div
          className="flex flex-wrap items-center gap-1.5 rounded-xl px-4 py-2.5 text-xs"
          style={{
            background: "var(--surface-inset)",
            border: "1px solid var(--border-hairline)",
          }}
        >
          <span className="font-medium text-[var(--ink-secondary)]">
            {t(locale, "preservedKeys")} ({draft.unknownKeys.length}):
          </span>
          {draft.unknownKeys.map((k) => (
            <code
              key={k}
              className="rounded-md px-1.5 py-0.5 font-mono text-[11px] text-[var(--ink-primary)]"
              style={{
                background: "var(--surface-elevated)",
                border: "1px solid var(--border-hairline)",
              }}
            >
              {k}
            </code>
          ))}
        </div>
      )}

      {/* Section 1: Execution */}
      <InsetGroup title={t(locale, "programAndArgs")}>
        <InsetRow label="Label" hint={locale === "zh" ? "唯一任务标识符" : "Unique launchd identifier"}>
          <input
            value={draft.label}
            onChange={(e) => setDraft({ ...draft, label: e.target.value })}
            className="mac-input w-full rounded-lg px-3 py-1.5 font-mono text-xs"
          />
        </InsetRow>

        <InsetRow
          label="Program"
          hint={locale === "zh" ? "若下方已填 ProgramArguments 可留空" : "Optional when ProgramArguments is set"}
        >
          <div className="flex gap-1.5">
            <input
              value={draft.program ?? ""}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  program: e.target.value.trim() ? e.target.value : null,
                })
              }
              placeholder="/usr/local/bin/my-tool"
              className="mac-input flex-1 rounded-lg px-3 py-1.5 font-mono text-xs"
            />
            <button
              type="button"
              onClick={() =>
                void pickPath(false, (p) => setDraft({ ...draft, program: p }))
              }
              className="mac-btn rounded-lg px-2.5"
              title={t(locale, "browse")}
            >
              <FolderOpen className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
            </button>
          </div>
        </InsetRow>

        <InsetRow
          label="ProgramArguments"
          hint={locale === "zh" ? "第 0 项通常为可执行程序绝对路径" : "Index 0 is typically the absolute binary path"}
          align="start"
        >
          <div className="space-y-2">
            {draft.programArguments.map((arg, idx) => (
              <div key={idx} className="flex items-center gap-1.5">
                <span className="w-6 text-right font-mono text-[10.5px] text-[var(--ink-muted)] tabular-nums">
                  {idx}
                </span>
                <input
                  value={arg}
                  onChange={(e) => {
                    const next = [...draft.programArguments];
                    next[idx] = e.target.value;
                    setDraft({ ...draft, programArguments: next });
                  }}
                  className="mac-input flex-1 rounded-lg px-2.5 py-1.5 font-mono text-xs"
                />
                {idx === 0 && (
                  <button
                    type="button"
                    onClick={() =>
                      void pickPath(false, (p) => {
                        const next = [...draft.programArguments];
                        next[0] = p;
                        setDraft({ ...draft, programArguments: next });
                      })
                    }
                    className="mac-btn rounded-lg p-1.5"
                  >
                    <FolderOpen className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
                  </button>
                )}
                <button
                  type="button"
                  onClick={() =>
                    setDraft({
                      ...draft,
                      programArguments: draft.programArguments.filter(
                        (_, i) => i !== idx
                      ),
                    })
                  }
                  className="rounded-lg p-1.5 text-[var(--ink-muted)] transition hover:bg-rose-500/10 hover:text-rose-500"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            ))}
            <button
              type="button"
              onClick={() =>
                setDraft({
                  ...draft,
                  programArguments: [...draft.programArguments, ""],
                })
              }
              className="mac-btn inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-[11px] font-medium text-[var(--ink-secondary)]"
            >
              <Plus className="h-3 w-3" /> {t(locale, "addRow")}
            </button>
          </div>
        </InsetRow>
      </InsetGroup>

      {/* Section 2: Schedule & Triggers */}
      <InsetGroup title={t(locale, "schedule")}>
        <InsetRow
          label="RunAtLoad"
          hint={locale === "zh" ? "登录或加载任务时立即触发一次" : "Run once immediately when loaded or on login"}
        >
          <div className="flex items-center justify-end sm:justify-start">
            <MacSwitch
              checked={draft.runAtLoad}
              onChange={(v) => setDraft({ ...draft, runAtLoad: v })}
            />
          </div>
        </InsetRow>

        <InsetRow
          label="KeepAlive"
          hint={locale === "zh" ? "控制进程退出后是否自动拉起" : "Restart automatically when the process exits"}
        >
          <select
            value={draft.keepAlive.kind}
            onChange={(e) => {
              const val = e.target.value as KeepAliveSetting["kind"];
              if (
                val === "conditional" &&
                detail.config?.keepAlive.kind === "conditional"
              ) {
                setDraft({ ...draft, keepAlive: detail.config.keepAlive });
              } else if (val === "always") {
                setDraft({ ...draft, keepAlive: { kind: "always" } });
              } else if (val === "never") {
                setDraft({ ...draft, keepAlive: { kind: "never" } });
              } else {
                setDraft({ ...draft, keepAlive: { kind: "unset" } });
              }
            }}
            className="mac-input rounded-lg px-3 py-1.5 text-xs"
          >
            <option value="unset">{locale === "zh" ? "未设置" : "Unset"}</option>
            <option value="always">
              {locale === "zh" ? "始终保活 (true)" : "Always (true)"}
            </option>
            <option value="never">
              {locale === "zh" ? "禁用保活 (false)" : "Never (false)"}
            </option>
            {detail.config?.keepAlive.kind === "conditional" && (
              <option value="conditional">
                {locale === "zh"
                  ? `保留条件字典 (${detail.config.keepAlive.summary})`
                  : `Preserve Dict (${detail.config.keepAlive.summary})`}
              </option>
            )}
          </select>
        </InsetRow>

        <InsetRow
          label="StartInterval"
          hint={locale === "zh" ? "按固定秒数循环触发（留空关闭）" : "Repeat every N seconds (blank to disable)"}
        >
          <div className="flex flex-wrap items-center gap-1.5">
            <input
              type="number"
              min={0}
              value={draft.startInterval ?? ""}
              onChange={(e) => {
                const v = e.target.value.trim();
                const num = v === "" ? null : Number.parseInt(v, 10);
                setDraft({
                  ...draft,
                  startInterval: num && num > 0 ? num : null,
                });
              }}
              placeholder="3600"
              className="mac-input w-28 rounded-lg px-2.5 py-1.5 font-mono text-xs tabular-nums"
            />
            {INTERVAL_PRESETS.map((p) => {
              const active = draft.startInterval === p.secs;
              return (
                <button
                  key={p.secs}
                  type="button"
                  onClick={() => setDraft({ ...draft, startInterval: p.secs })}
                  className={`rounded-lg px-2.5 py-1 font-mono text-[11px] font-medium transition ${
                    active
                      ? "bg-blue-500/15 text-blue-600 ring-1 ring-inset ring-blue-500/30 dark:text-blue-300"
                      : "mac-btn text-[var(--ink-secondary)]"
                  }`}
                >
                  {locale === "zh" ? p.zh : p.en}
                </button>
              );
            })}
            {draft.startInterval && (
              <button
                type="button"
                onClick={() => setDraft({ ...draft, startInterval: null })}
                className="rounded-md px-1.5 py-1 text-[11px] text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </div>
        </InsetRow>

        <InsetRow
          label="StartCalendarInterval"
          hint={locale === "zh" ? "按日历时间触发（类似 cron）" : "Calendar-based schedule (cron-like)"}
          align="start"
        >
          <div className="space-y-2.5">
            {draft.startCalendarIntervals.map((cal, idx) => (
              <div
                key={idx}
                className="space-y-2.5 rounded-xl p-3"
                style={{
                  background: "var(--surface-inset)",
                  border: "1px solid var(--border-hairline)",
                }}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  {/* Clickable Weekday Pills */}
                  <div className="flex flex-wrap items-center gap-1">
                    <button
                      type="button"
                      onClick={() => updateCalendar(idx, "weekday", null)}
                      className={`rounded-md px-2 py-0.5 text-[11px] font-medium transition ${
                        cal.weekday === null
                          ? "bg-blue-500/15 text-blue-600 ring-1 ring-inset ring-blue-500/30 dark:text-blue-300"
                          : "text-[var(--ink-muted)] hover:bg-[var(--hover-bg)]"
                      }`}
                    >
                      {locale === "zh" ? "每天" : "Every"}
                    </button>
                    {WEEKDAYS.map((w) => {
                      const active =
                        cal.weekday === w.val || (w.val === 0 && cal.weekday === 7);
                      return (
                        <button
                          key={w.val}
                          type="button"
                          onClick={() => updateCalendar(idx, "weekday", w.val)}
                          className={`rounded-md px-2 py-0.5 text-[11px] font-medium transition ${
                            active
                              ? "bg-blue-500/15 text-blue-600 ring-1 ring-inset ring-blue-500/30 dark:text-blue-300"
                              : "text-[var(--ink-secondary)] hover:bg-[var(--hover-bg)]"
                          }`}
                        >
                          {locale === "zh" ? w.zh : w.en}
                        </button>
                      );
                    })}
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      setDraft({
                        ...draft,
                        startCalendarIntervals: draft.startCalendarIntervals.filter(
                          (_, i) => i !== idx
                        ),
                      })
                    }
                    className="rounded-md p-1 text-[var(--ink-muted)] hover:bg-rose-500/10 hover:text-rose-500"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>

                <div className="grid grid-cols-4 gap-2">
                  {(
                    [
                      ["month", locale === "zh" ? "月 (1-12)" : "Month"],
                      ["day", locale === "zh" ? "日 (1-31)" : "Day"],
                      ["hour", locale === "zh" ? "时 (0-23)" : "Hour"],
                      ["minute", locale === "zh" ? "分 (0-59)" : "Min"],
                    ] as const
                  ).map(([field, fieldLabel]) => (
                    <div key={field}>
                      <div className="mb-0.5 text-[10px] text-[var(--ink-muted)]">
                        {fieldLabel}
                      </div>
                      <input
                        type="number"
                        value={cal[field] ?? ""}
                        placeholder="*"
                        onChange={(e) => {
                          const raw = e.target.value.trim();
                          const n = raw === "" ? null : Number.parseInt(raw, 10);
                          updateCalendar(idx, field, Number.isNaN(n) ? null : n);
                        }}
                        className="mac-input w-full rounded-md px-2 py-1 font-mono text-xs tabular-nums"
                      />
                    </div>
                  ))}
                </div>
              </div>
            ))}

            <button
              type="button"
              onClick={() =>
                setDraft({
                  ...draft,
                  startCalendarIntervals: [
                    ...draft.startCalendarIntervals,
                    { month: null, day: null, weekday: null, hour: 9, minute: 0 },
                  ],
                })
              }
              className="mac-btn inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-[11px] font-medium text-[var(--ink-secondary)]"
            >
              <Plus className="h-3 w-3" /> {t(locale, "addRow")}
            </button>
          </div>
        </InsetRow>

        <InsetRow
          label="WatchPaths"
          hint={locale === "zh" ? "目录/文件变更时触发任务" : "Trigger when watched paths change"}
          align="start"
        >
          <div className="space-y-2">
            {draft.watchPaths.map((wp, idx) => (
              <div key={idx} className="flex items-center gap-1.5">
                <input
                  value={wp}
                  onChange={(e) => {
                    const next = [...draft.watchPaths];
                    next[idx] = e.target.value;
                    setDraft({ ...draft, watchPaths: next });
                  }}
                  placeholder="/Users/you/Downloads"
                  className="mac-input flex-1 rounded-lg px-2.5 py-1.5 font-mono text-xs"
                />
                <button
                  type="button"
                  onClick={() =>
                    void pickPath(true, (p) => {
                      const next = [...draft.watchPaths];
                      next[idx] = p;
                      setDraft({ ...draft, watchPaths: next });
                    })
                  }
                  className="mac-btn rounded-lg p-1.5"
                >
                  <FolderOpen className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
                </button>
                <button
                  type="button"
                  onClick={() =>
                    setDraft({
                      ...draft,
                      watchPaths: draft.watchPaths.filter((_, i) => i !== idx),
                    })
                  }
                  className="rounded-lg p-1.5 text-[var(--ink-muted)] hover:bg-rose-500/10 hover:text-rose-500"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            ))}
            <button
              type="button"
              onClick={() =>
                setDraft({ ...draft, watchPaths: [...draft.watchPaths, ""] })
              }
              className="mac-btn inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-[11px] font-medium text-[var(--ink-secondary)]"
            >
              <Plus className="h-3 w-3" /> {t(locale, "addRow")}
            </button>
          </div>
        </InsetRow>
      </InsetGroup>

      {/* Section 3: Paths & Environment */}
      <InsetGroup
        title={
          locale === "zh"
            ? "日志、工作目录与环境变量"
            : "Logs, Working Directory & Environment"
        }
      >
        {(
          [
            ["workingDirectory", "WorkingDirectory", true],
            ["standardOutPath", "StandardOutPath", false],
            ["standardErrorPath", "StandardErrorPath", false],
          ] as const
        ).map(([field, labelText, isDir]) => (
          <InsetRow key={field} label={labelText}>
            <div className="flex gap-1.5">
              <input
                value={draft[field] ?? ""}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    [field]: e.target.value.trim() ? e.target.value : null,
                  })
                }
                className="mac-input flex-1 rounded-lg px-3 py-1.5 font-mono text-xs"
              />
              <button
                type="button"
                onClick={() =>
                  void pickPath(isDir, (p) => setDraft({ ...draft, [field]: p }))
                }
                className="mac-btn rounded-lg px-2.5"
              >
                <FolderOpen className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
              </button>
            </div>
          </InsetRow>
        ))}

        <InsetRow label="EnvironmentVariables" align="start">
          <div className="space-y-2">
            {draft.environmentVariables.map((env, idx) => (
              <div key={idx} className="flex items-center gap-1.5">
                <input
                  value={env.key}
                  placeholder="KEY"
                  onChange={(e) => {
                    const next = [...draft.environmentVariables];
                    next[idx] = { ...next[idx], key: e.target.value };
                    setDraft({ ...draft, environmentVariables: next });
                  }}
                  className="mac-input w-2/5 rounded-lg px-2.5 py-1.5 font-mono text-xs"
                />
                <input
                  value={env.value}
                  placeholder="value"
                  onChange={(e) => {
                    const next = [...draft.environmentVariables];
                    next[idx] = { ...next[idx], value: e.target.value };
                    setDraft({ ...draft, environmentVariables: next });
                  }}
                  className="mac-input flex-1 rounded-lg px-2.5 py-1.5 font-mono text-xs"
                />
                <button
                  type="button"
                  onClick={() =>
                    setDraft({
                      ...draft,
                      environmentVariables: draft.environmentVariables.filter(
                        (_, i) => i !== idx
                      ),
                    })
                  }
                  className="rounded-lg p-1.5 text-[var(--ink-muted)] hover:bg-rose-500/10 hover:text-rose-500"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            ))}
            <button
              type="button"
              onClick={() =>
                setDraft({
                  ...draft,
                  environmentVariables: [
                    ...draft.environmentVariables,
                    { key: "", value: "" },
                  ],
                })
              }
              className="mac-btn inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-[11px] font-medium text-[var(--ink-secondary)]"
            >
              <Plus className="h-3 w-3" /> {t(locale, "addRow")}
            </button>
          </div>
        </InsetRow>
      </InsetGroup>

      {/* Diff Preview Modal */}
      {diffPreview && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-xs">
          <div
            className="flex max-h-[85vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl shadow-2xl"
            style={{
              background: "var(--surface-elevated)",
              border: "1px solid var(--border-strong)",
            }}
          >
            <div className="mac-hairline-b flex items-center justify-between px-5 py-3.5">
              <div className="flex items-center gap-2 text-[13px] font-semibold">
                <FileDiff className="h-4 w-4 text-[var(--ink-secondary)]" />
                <span>{t(locale, "diffPreviewTitle")}</span>
              </div>
              <button
                onClick={() => setDiffPreview(null)}
                className="rounded-md p-1 text-[var(--ink-muted)] hover:bg-[var(--hover-bg)]"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="flex-1 space-y-3.5 overflow-auto p-5">
              <div
                className="rounded-xl px-3.5 py-2.5 text-xs text-[var(--ink-secondary)]"
                style={{
                  background: "var(--surface-inset)",
                  border: "1px solid var(--border-hairline)",
                }}
              >
                <span>{t(locale, "backupNotice")}</span>{" "}
                <code className="font-mono text-[11px] text-[var(--ink-primary)]">
                  {shortenHomePath(diffPreview.backupDir)}
                </code>
              </div>

              {diffPreview.convertsFromBinary && (
                <div className="rounded-xl border border-amber-500/25 bg-amber-500/10 px-3.5 py-2.5 text-xs text-amber-800 dark:text-amber-200">
                  {t(locale, "binaryNotice")}
                </div>
              )}

              {!diffPreview.hasChanges ? (
                <p className="py-8 text-center text-xs text-[var(--ink-muted)]">
                  {t(locale, "noChanges")}
                </p>
              ) : (
                <div className="overflow-auto rounded-xl border border-white/10 bg-[#0d0f13] py-3 font-mono text-[11.5px] leading-[1.6]">
                  {diffPreview.unifiedDiff.split("\n").map((line, idx) => {
                    const cls =
                      line.startsWith("+") && !line.startsWith("+++")
                        ? "bg-emerald-500/15 text-emerald-300"
                        : line.startsWith("-") && !line.startsWith("---")
                        ? "bg-rose-500/15 text-rose-300"
                        : line.startsWith("@@")
                        ? "bg-sky-500/10 text-sky-400"
                        : "text-neutral-400";
                    return (
                      <div key={idx} className={`px-4 whitespace-pre-wrap break-all ${cls}`}>
                        {line || " "}
                      </div>
                    );
                  })}
                </div>
              )}

              <div className="flex items-center justify-between pt-1">
                <span className="text-xs text-[var(--ink-secondary)]">
                  {t(locale, "saveAndReload")}
                </span>
                <MacSwitch checked={reloadOnSave} onChange={setReloadOnSave} />
              </div>
            </div>

            <div
              className="mac-hairline-t flex items-center justify-end gap-2 px-5 py-3"
              style={{ background: "var(--surface-inset)" }}
            >
              <button
                onClick={() => setDiffPreview(null)}
                className="mac-btn rounded-lg px-3 py-1.5 text-xs font-medium"
              >
                {t(locale, "cancel")}
              </button>
              <button
                disabled={!diffPreview.hasChanges || saving}
                onClick={() => void handleConfirmSave()}
                className="mac-btn-primary inline-flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-medium disabled:opacity-50"
              >
                <Save className="h-3.5 w-3.5" />
                {t(locale, "confirmSave")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
