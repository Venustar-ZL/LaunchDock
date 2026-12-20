import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Clock,
  Code2,
  FolderOpen,
  FolderSearch,
  HeartPulse,
  LogIn,
  Plus,
  Trash2,
  X,
} from "lucide-react";
import { api, errorMessage } from "../api";
import type { CreateJobRequest, TemplateKind } from "../types";
import { t, type Locale } from "../i18n";
import { MacSwitch, SegmentedControl } from "./ui";

interface Props {
  locale: Locale;
  onCreated: (label: string) => void;
  onClose: () => void;
}

const TEMPLATES: Array<{
  kind: TemplateKind;
  zh: string;
  en: string;
  descZh: string;
  descEn: string;
  icon: typeof Clock;
}> = [
  {
    kind: "scheduledScript",
    zh: "定时脚本",
    en: "Scheduled Script",
    descZh: "按固定间隔或日历时间自动运行",
    descEn: "Run on a fixed interval or calendar time",
    icon: Clock,
  },
  {
    kind: "loginItem",
    zh: "登录启动",
    en: "Login Item",
    descZh: "登录 macOS 时执行一次初始化任务",
    descEn: "Run once automatically on login",
    icon: LogIn,
  },
  {
    kind: "keepAliveService",
    zh: "保活进程",
    en: "Keep-Alive Service",
    descZh: "常驻后台服务，异常退出自动拉起",
    descEn: "Long-running daemon that auto-restarts",
    icon: HeartPulse,
  },
  {
    kind: "folderWatcher",
    zh: "文件夹监听",
    en: "Folder Watcher",
    descZh: "目录内容变化时自动触发脚本",
    descEn: "Trigger whenever watched folders change",
    icon: FolderSearch,
  },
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

export function NewJobModal({ locale, onCreated, onClose }: Props) {
  const [template, setTemplate] = useState<TemplateKind>("scheduledScript");
  const [label, setLabel] = useState("com.user.my-job");
  const [program, setProgram] = useState("/bin/zsh");
  const [args, setArgs] = useState<string[]>([""]);
  const [workingDirectory, setWorkingDirectory] = useState("");
  const [scheduleMode, setScheduleMode] = useState<"interval" | "calendar">(
    "interval"
  );
  const [intervalSecs, setIntervalSecs] = useState("3600");
  const [calWeekday, setCalWeekday] = useState<number | null>(null);
  const [calHour, setCalHour] = useState("9");
  const [calMinute, setCalMinute] = useState("0");
  const [watchPaths, setWatchPaths] = useState<string[]>([""]);
  const [runAtLoad, setRunAtLoad] = useState(false);
  const [loadAfterCreate, setLoadAfterCreate] = useState(true);
  const [tab, setTab] = useState<"form" | "xml">("form");
  const [xmlPreview, setXmlPreview] = useState<string>("");
  const [submitting, setSubmitting] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const buildRequest = (): CreateJobRequest => {
    const parseOptInt = (v: string): number | null => {
      const n = Number.parseInt(v.trim(), 10);
      return Number.isNaN(n) ? null : n;
    };

    const startCalendarIntervals =
      template === "scheduledScript" && scheduleMode === "calendar"
        ? [
            {
              month: null,
              day: null,
              weekday: calWeekday,
              hour: parseOptInt(calHour),
              minute: parseOptInt(calMinute),
            },
          ]
        : [];

    const startInterval =
      template === "scheduledScript" && scheduleMode === "interval"
        ? parseOptInt(intervalSecs) ?? 3600
        : null;

    return {
      template,
      label: label.trim(),
      program: program.trim(),
      args: args.map((a) => a.trim()).filter(Boolean),
      workingDirectory: workingDirectory.trim() || null,
      startInterval,
      startCalendarIntervals,
      watchPaths:
        template === "folderWatcher"
          ? watchPaths.map((p) => p.trim()).filter(Boolean)
          : [],
      standardOutPath: null,
      standardErrorPath: null,
      runAtLoad:
        template === "loginItem" || template === "keepAliveService"
          ? true
          : runAtLoad,
      keepAlive: template === "keepAliveService",
      loadAfterCreate,
    };
  };

  const handleTabChange = async (next: "form" | "xml") => {
    if (next === "form") {
      setTab("form");
      return;
    }
    setErr(null);
    try {
      const xml = await api.previewTemplateXml(buildRequest());
      setXmlPreview(xml);
      setTab("xml");
    } catch (e) {
      setErr(errorMessage(e));
    }
  };

  const handleCreate = async () => {
    setSubmitting(true);
    setErr(null);
    try {
      const req = buildRequest();
      const res = await api.createJobFromTemplate(req);
      if (res.reloadResult && !res.reloadResult.ok) {
        setErr(
          `Plist created, but launchctl bootstrap failed: ${res.reloadResult.stderr}`
        );
        onCreated(req.label);
        return;
      }
      onCreated(req.label);
      onClose();
    } catch (e) {
      setErr(errorMessage(e));
    } finally {
      setSubmitting(false);
    }
  };

  const pickPath = async (
    directory: boolean,
    onPicked: (path: string) => void
  ) => {
    try {
      const selected = await open({ directory, multiple: false });
      if (typeof selected === "string" && selected) onPicked(selected);
    } catch {
      // canceled
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-xs">
      <div
        className="flex max-h-[88vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl shadow-2xl"
        style={{
          background: "var(--surface-elevated)",
          border: "1px solid var(--border-strong)",
        }}
      >
        {/* Header */}
        <div className="mac-hairline-b flex items-center justify-between px-5 py-3.5">
          <div className="flex items-center gap-3">
            <h2 className="text-[13.5px] font-semibold">
              {t(locale, "newJobTitle")}
            </h2>
            <SegmentedControl
              size="sm"
              value={tab}
              onChange={(v) => void handleTabChange(v)}
              options={[
                { value: "form", label: t(locale, "formStep") },
                {
                  value: "xml",
                  label: t(locale, "previewXml"),
                  icon: <Code2 className="h-3 w-3" />,
                },
              ]}
            />
          </div>
          <button
            onClick={onClose}
            className="rounded-md p-1 text-[var(--ink-muted)] hover:bg-[var(--hover-bg)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Body */}
        <div className="flex-1 space-y-4 overflow-auto p-5">
          {err && (
            <div className="rounded-xl border border-rose-500/25 bg-rose-500/10 px-3.5 py-2.5 text-xs text-rose-700 dark:text-rose-200">
              {err}
            </div>
          )}

          {tab === "xml" ? (
            <pre className="overflow-auto rounded-xl border border-white/10 bg-[#0d0f13] p-4 font-mono text-[12px] leading-relaxed text-emerald-300">
              {xmlPreview}
            </pre>
          ) : (
            <>
              {/* 4 Template Tiles */}
              <div className="grid grid-cols-2 gap-2.5">
                {TEMPLATES.map((item) => {
                  const Icon = item.icon;
                  const active = template === item.kind;
                  return (
                    <button
                      key={item.kind}
                      type="button"
                      onClick={() => setTemplate(item.kind)}
                      className={`flex items-start gap-3 rounded-xl p-3 text-left transition ${
                        active
                          ? "bg-blue-500/[0.08] ring-1 ring-inset ring-blue-500/45"
                          : "hover:bg-[var(--hover-bg)]"
                      }`}
                      style={
                        active
                          ? undefined
                          : { border: "1px solid var(--border-hairline)" }
                      }
                    >
                      <span
                        className={`mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-lg ${
                          active
                            ? "bg-blue-500/15 text-blue-600 dark:text-blue-400"
                            : "bg-neutral-500/10 text-[var(--ink-secondary)]"
                        }`}
                      >
                        <Icon className="h-4 w-4" />
                      </span>
                      <div>
                        <div className="text-xs font-semibold">
                          {locale === "zh" ? item.zh : item.en}
                        </div>
                        <div className="mt-0.5 text-[11px] leading-snug text-[var(--ink-muted)]">
                          {locale === "zh" ? item.descZh : item.descEn}
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>

              {/* Label & Program */}
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div>
                  <label className="mb-1 block text-xs font-medium">
                    Label <span className="text-rose-500">*</span>
                  </label>
                  <input
                    value={label}
                    onChange={(e) => setLabel(e.target.value)}
                    placeholder="com.user.backup-notes"
                    className="mac-input w-full rounded-lg px-3 py-1.5 font-mono text-xs"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-xs font-medium">
                    Program <span className="text-rose-500">*</span>
                  </label>
                  <div className="flex gap-1.5">
                    <input
                      value={program}
                      onChange={(e) => setProgram(e.target.value)}
                      placeholder="/bin/zsh"
                      className="mac-input flex-1 rounded-lg px-3 py-1.5 font-mono text-xs"
                    />
                    <button
                      type="button"
                      onClick={() => void pickPath(false, setProgram)}
                      className="mac-btn rounded-lg px-2.5"
                    >
                      <FolderOpen className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
                    </button>
                  </div>
                </div>
              </div>

              {/* Arguments */}
              <div>
                <div className="mb-1 flex items-center justify-between">
                  <label className="text-xs font-medium">
                    {locale === "zh"
                      ? "脚本路径 / 参数"
                      : "Script Path / Arguments"}
                  </label>
                  <button
                    type="button"
                    onClick={() => setArgs([...args, ""])}
                    className="inline-flex items-center gap-1 text-[11px] font-medium text-blue-600 hover:underline dark:text-blue-400"
                  >
                    <Plus className="h-3 w-3" /> {t(locale, "addRow")}
                  </button>
                </div>
                <div className="space-y-1.5">
                  {args.map((arg, idx) => (
                    <div key={idx} className="flex items-center gap-1.5">
                      <input
                        value={arg}
                        onChange={(e) => {
                          const next = [...args];
                          next[idx] = e.target.value;
                          setArgs(next);
                        }}
                        placeholder={
                          idx === 0 ? "/Users/you/scripts/task.sh" : "--flag"
                        }
                        className="mac-input flex-1 rounded-lg px-3 py-1.5 font-mono text-xs"
                      />
                      {idx === 0 && (
                        <button
                          type="button"
                          onClick={() =>
                            void pickPath(false, (p) => {
                              const next = [...args];
                              next[0] = p;
                              setArgs(next);
                            })
                          }
                          className="mac-btn rounded-lg p-1.5"
                        >
                          <FolderOpen className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
                        </button>
                      )}
                      {args.length > 1 && (
                        <button
                          type="button"
                          onClick={() =>
                            setArgs(args.filter((_, i) => i !== idx))
                          }
                          className="rounded-lg p-1.5 text-[var(--ink-muted)] hover:text-rose-500"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      )}
                    </div>
                  ))}
                </div>
              </div>

              {/* Template-specific options */}
              {template === "scheduledScript" && (
                <div
                  className="space-y-3 rounded-xl p-3.5"
                  style={{
                    background: "var(--surface-inset)",
                    border: "1px solid var(--border-hairline)",
                  }}
                >
                  <SegmentedControl
                    size="sm"
                    value={scheduleMode}
                    onChange={setScheduleMode}
                    options={[
                      {
                        value: "interval",
                        label:
                          locale === "zh"
                            ? "固定间隔 (StartInterval)"
                            : "Fixed Interval",
                      },
                      {
                        value: "calendar",
                        label:
                          locale === "zh"
                            ? "日历时间 (StartCalendarInterval)"
                            : "Calendar Schedule",
                      },
                    ]}
                  />

                  {scheduleMode === "interval" ? (
                    <div className="flex items-center gap-2 text-xs">
                      <span className="text-[var(--ink-secondary)]">
                        {locale === "zh" ? "间隔（秒）" : "Interval (seconds)"}
                      </span>
                      <input
                        type="number"
                        min={1}
                        value={intervalSecs}
                        onChange={(e) => setIntervalSecs(e.target.value)}
                        className="mac-input w-28 rounded-lg px-2.5 py-1 font-mono text-xs tabular-nums"
                      />
                    </div>
                  ) : (
                    <div className="space-y-2.5">
                      <div className="flex flex-wrap items-center gap-1">
                        <button
                          type="button"
                          onClick={() => setCalWeekday(null)}
                          className={`rounded-md px-2 py-0.5 text-[11px] font-medium ${
                            calWeekday === null
                              ? "bg-blue-500/15 text-blue-600 ring-1 ring-inset ring-blue-500/30 dark:text-blue-300"
                              : "text-[var(--ink-muted)]"
                          }`}
                        >
                          {locale === "zh" ? "每天" : "Daily"}
                        </button>
                        {WEEKDAYS.map((w) => (
                          <button
                            key={w.val}
                            type="button"
                            onClick={() => setCalWeekday(w.val)}
                            className={`rounded-md px-2 py-0.5 text-[11px] font-medium ${
                              calWeekday === w.val
                                ? "bg-blue-500/15 text-blue-600 ring-1 ring-inset ring-blue-500/30 dark:text-blue-300"
                                : "text-[var(--ink-secondary)]"
                            }`}
                          >
                            {locale === "zh" ? w.zh : w.en}
                          </button>
                        ))}
                      </div>
                      <div className="flex items-center gap-2 text-xs">
                        <span className="text-[var(--ink-secondary)]">
                          {locale === "zh" ? "触发时间" : "Time"}
                        </span>
                        <input
                          type="number"
                          min={0}
                          max={23}
                          value={calHour}
                          onChange={(e) => setCalHour(e.target.value)}
                          className="mac-input w-16 rounded-lg px-2 py-1 text-center font-mono text-xs tabular-nums"
                        />
                        <span>:</span>
                        <input
                          type="number"
                          min={0}
                          max={59}
                          value={calMinute}
                          onChange={(e) => setCalMinute(e.target.value)}
                          className="mac-input w-16 rounded-lg px-2 py-1 text-center font-mono text-xs tabular-nums"
                        />
                      </div>
                    </div>
                  )}

                  <div className="flex items-center justify-between pt-0.5 text-xs">
                    <span className="text-[var(--ink-secondary)]">
                      RunAtLoad (
                      {locale === "zh"
                        ? "加载时立刻运行一次"
                        : "also run immediately on load"}
                      )
                    </span>
                    <MacSwitch checked={runAtLoad} onChange={setRunAtLoad} />
                  </div>
                </div>
              )}

              {template === "folderWatcher" && (
                <div
                  className="space-y-2 rounded-xl p-3.5"
                  style={{
                    background: "var(--surface-inset)",
                    border: "1px solid var(--border-hairline)",
                  }}
                >
                  <div className="flex items-center justify-between">
                    <label className="text-xs font-medium">
                      WatchPaths <span className="text-rose-500">*</span>
                    </label>
                    <button
                      type="button"
                      onClick={() => setWatchPaths([...watchPaths, ""])}
                      className="inline-flex items-center gap-1 text-[11px] font-medium text-blue-600 dark:text-blue-400"
                    >
                      <Plus className="h-3 w-3" /> {t(locale, "addRow")}
                    </button>
                  </div>
                  {watchPaths.map((wp, idx) => (
                    <div key={idx} className="flex items-center gap-1.5">
                      <input
                        value={wp}
                        onChange={(e) => {
                          const next = [...watchPaths];
                          next[idx] = e.target.value;
                          setWatchPaths(next);
                        }}
                        placeholder="/Users/you/Downloads"
                        className="mac-input flex-1 rounded-lg px-2.5 py-1.5 font-mono text-xs"
                      />
                      <button
                        type="button"
                        onClick={() =>
                          void pickPath(true, (p) => {
                            const next = [...watchPaths];
                            next[idx] = p;
                            setWatchPaths(next);
                          })
                        }
                        className="mac-btn rounded-lg p-1.5"
                      >
                        <FolderOpen className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
                      </button>
                    </div>
                  ))}
                </div>
              )}

              {/* Working Directory */}
              <div>
                <label className="mb-1 block text-xs font-medium">
                  WorkingDirectory{" "}
                  <span className="font-normal text-[var(--ink-muted)]">
                    (optional)
                  </span>
                </label>
                <div className="flex gap-1.5">
                  <input
                    value={workingDirectory}
                    onChange={(e) => setWorkingDirectory(e.target.value)}
                    placeholder="/Users/you/Projects"
                    className="mac-input flex-1 rounded-lg px-3 py-1.5 font-mono text-xs"
                  />
                  <button
                    type="button"
                    onClick={() => void pickPath(true, setWorkingDirectory)}
                    className="mac-btn rounded-lg px-2.5"
                  >
                    <FolderOpen className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
                  </button>
                </div>
              </div>

              <div className="flex items-center justify-between pt-1">
                <div>
                  <div className="text-xs font-medium">
                    {t(locale, "loadAfterCreate")}
                  </div>
                  <div className="mt-0.5 text-[11px] text-[var(--ink-muted)]">
                    {locale === "zh"
                      ? "默认日志输出至 ~/Library/Logs/<Label>.out.log"
                      : "Logs default to ~/Library/Logs/<Label>.out.log"}
                  </div>
                </div>
                <MacSwitch
                  checked={loadAfterCreate}
                  onChange={setLoadAfterCreate}
                />
              </div>
            </>
          )}
        </div>

        {/* Footer */}
        <div
          className="mac-hairline-t flex items-center justify-end gap-2 px-5 py-3"
          style={{ background: "var(--surface-inset)" }}
        >
          <button
            onClick={onClose}
            className="mac-btn rounded-lg px-3 py-1.5 text-xs font-medium"
          >
            {t(locale, "cancel")}
          </button>
          <button
            disabled={submitting}
            onClick={() => void handleCreate()}
            className="mac-btn-primary inline-flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-medium disabled:opacity-50"
          >
            <Plus className="h-3.5 w-3.5" />
            {t(locale, "createJob")}
          </button>
        </div>
      </div>
    </div>
  );
}
