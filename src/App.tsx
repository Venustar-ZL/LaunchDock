import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  Download,
  ExternalLink,
  FileText,
  FolderOpen,
  Info,
  Monitor,
  Moon,
  Pin,
  PinOff,
  Play,
  Plus,
  Power,
  PowerOff,
  RefreshCw,
  RotateCw,
  Search,
  Settings2,
  Square,
  Stethoscope,
  Sun,
  Upload,
  X,
} from "lucide-react";
import { api, errorMessage } from "./api";
import { resolveLocale, t } from "./i18n";
import { shortenHomePath, splitJobLabel } from "./utils";
import type {
  ActionResult,
  AppPrefs,
  CommandPreview,
  DoctorIssue,
  JobAction,
  JobDetail,
  JobListResponse,
} from "./types";
import { StatusBadge, StatusDot } from "./components/StatusBadge";
import { CommandPreviewModal } from "./components/CommandPreviewModal";
import { OverviewTab } from "./components/OverviewTab";
import { LogsTab } from "./components/LogsTab";
import { EditTab } from "./components/EditTab";
import { DoctorView } from "./components/DoctorView";
import { NewJobModal } from "./components/NewJobModal";
import { CopyButton, SegmentedControl } from "./components/ui";

type SidebarFilter = "all" | "active" | "issues";
type DetailTab = "overview" | "logs" | "edit";
type MainMode = "job" | "doctor";
type ThemeMode = "system" | "light" | "dark";

interface PendingCommand {
  mode: "action" | "fix";
  label: string;
  action?: JobAction;
  preview: CommandPreview | null;
  fixIssue?: DoctorIssue;
  running: boolean;
  result: ActionResult | null;
}

export function App() {
  const [prefs, setPrefs] = useState<AppPrefs>({
    pinnedLabels: [],
    locale: "auto",
  });
  const [theme, setTheme] = useState<ThemeMode>(() => {
    const saved = localStorage.getItem("launchdock-theme");
    return saved === "light" || saved === "dark" ? saved : "system";
  });
  const [listResp, setListResp] = useState<JobListResponse | null>(null);
  const [selectedLabel, setSelectedLabel] = useState<string | null>(null);
  const [detail, setDetail] = useState<JobDetail | null>(null);
  const [detailTab, setDetailTab] = useState<DetailTab>("overview");
  const [mainMode, setMainMode] = useState<MainMode>("job");
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<SidebarFilter>("all");
  const [doctorIssues, setDoctorIssues] = useState<DoctorIssue[]>([]);
  const [doctorLoading, setDoctorLoading] = useState(false);
  const [showNewJob, setShowNewJob] = useState(false);
  const [pendingCmd, setPendingCmd] = useState<PendingCommand | null>(null);
  const [globalError, setGlobalError] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);

  const searchRef = useRef<HTMLInputElement | null>(null);
  const locale = resolveLocale(prefs.locale);

  // Sync light/dark class on <html>
  useEffect(() => {
    const root = document.documentElement;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const dark =
        theme === "dark" || (theme === "system" && mq.matches);
      root.classList.toggle("dark", dark);
    };
    apply();
    localStorage.setItem("launchdock-theme", theme);
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [theme]);

  const cycleTheme = () => {
    setTheme((cur) =>
      cur === "system" ? "dark" : cur === "dark" ? "light" : "system"
    );
  };

  const refreshList = useCallback(async () => {
    try {
      const resp = await api.listJobs();
      setListResp(resp);
      setGlobalError(resp.launchctlError);
      setSelectedLabel((prev) => {
        if (prev && resp.jobs.some((j) => j.label === prev)) return prev;
        // Prefer selecting a healthy loaded job first over broken stubs
        const healthy = resp.jobs.find((j) => j.status !== "invalidConfig");
        return healthy?.label ?? resp.jobs[0]?.label ?? null;
      });
    } catch (e) {
      setGlobalError(errorMessage(e));
    }
  }, []);

  const refreshDetail = useCallback(async (label: string | null) => {
    if (!label) {
      setDetail(null);
      return;
    }
    try {
      const d = await api.getJobDetail(label);
      setDetail(d);
    } catch {
      // job may have been deleted
    }
  }, []);

  const runDoctorScan = useCallback(async () => {
    setDoctorLoading(true);
    try {
      const issues = await api.runDoctorAll();
      setDoctorIssues(issues);
    } catch (e) {
      setGlobalError(errorMessage(e));
    } finally {
      setDoctorLoading(false);
    }
  }, []);

  // Initial load + 3-second polling ONLY while window is open
  useEffect(() => {
    void api.getPrefs().then(setPrefs).catch(() => {});
    void refreshList();

    const timer = window.setInterval(() => {
      void refreshList();
    }, 3000);
    return () => window.clearInterval(timer);
  }, [refreshList]);

  // Refresh selected job detail on selection change or when its summary state changes
  const selectedSummary = useMemo(
    () => listResp?.jobs.find((j) => j.label === selectedLabel) ?? null,
    [listResp, selectedLabel]
  );
  const selectedFingerprint = selectedSummary
    ? `${selectedSummary.status}:${selectedSummary.pid}:${selectedSummary.lastExitCode}:${selectedSummary.loaded}:${selectedSummary.disabled}:${selectedSummary.pinned}:${selectedSummary.issueCount}`
    : "";

  useEffect(() => {
    if (mainMode === "job" && selectedLabel) {
      void refreshDetail(selectedLabel);
    }
  }, [selectedLabel, selectedFingerprint, mainMode, refreshDetail]);

  // Menu bar tray deep-link
  useEffect(() => {
    const unlistenPromise = listen<string>("tray-select-job", (event) => {
      if (event.payload) {
        setMainMode("job");
        setSelectedLabel(event.payload);
        setDetailTab("overview");
      }
    });
    return () => {
      void unlistenPromise.then((u) => u());
    };
  }, []);

  // Keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        searchRef.current?.focus();
      } else if (e.key === "Escape") {
        if (pendingCmd && !pendingCmd.running) setPendingCmd(null);
        else if (showNewJob) setShowNewJob(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [pendingCmd, showNewJob]);

  const jobs = listResp?.jobs ?? [];

  const counts = useMemo(() => {
    let active = 0;
    let issues = 0;
    for (const j of jobs) {
      if (j.status === "running" || j.status === "waiting") active += 1;
      if (j.issueCount > 0 || j.status === "failed" || j.status === "invalidConfig") {
        issues += 1;
      }
    }
    return { all: jobs.length, active, issues };
  }, [jobs]);

  const filteredJobs = useMemo(() => {
    const q = search.trim().toLowerCase();
    return jobs.filter((j) => {
      if (
        filter === "active" &&
        j.status !== "running" &&
        j.status !== "waiting"
      ) {
        return false;
      }
      if (
        filter === "issues" &&
        j.issueCount === 0 &&
        j.status !== "failed" &&
        j.status !== "invalidConfig"
      ) {
        return false;
      }
      if (!q) return true;
      return (
        j.label.toLowerCase().includes(q) ||
        j.fileName.toLowerCase().includes(q) ||
        (j.program ?? "").toLowerCase().includes(q)
      );
    });
  }, [jobs, search, filter]);

  const handleManualRefresh = async () => {
    setRefreshing(true);
    await refreshList();
    if (mainMode === "doctor") {
      await runDoctorScan();
    } else if (selectedLabel) {
      await refreshDetail(selectedLabel);
    }
    setRefreshing(false);
  };

  const handleTogglePin = async (label: string) => {
    const exists = prefs.pinnedLabels.includes(label);
    const next = exists
      ? prefs.pinnedLabels.filter((l) => l !== label)
      : [...prefs.pinnedLabels, label];
    try {
      const updated = await api.setPinnedJobs(next);
      setPrefs(updated);
      await refreshList();
    } catch (e) {
      setGlobalError(errorMessage(e));
    }
  };

  const handleToggleLocale = async () => {
    const nextLocale = locale === "zh" ? "en" : "zh";
    try {
      const updated = await api.setLocale(nextLocale);
      setPrefs(updated);
    } catch {
      setPrefs((p) => ({ ...p, locale: nextLocale }));
    }
  };

  const openActionPreview = async (label: string, action: JobAction) => {
    try {
      const preview = await api.previewAction(label, action);
      setPendingCmd({
        mode: "action",
        label,
        action,
        preview,
        running: false,
        result: null,
      });
    } catch (e) {
      setGlobalError(errorMessage(e));
    }
  };

  const openDoctorFixPreview = (issue: DoctorIssue) => {
    if (!issue.fix) return;
    setPendingCmd({
      mode: "fix",
      label: issue.label,
      preview: null,
      fixIssue: issue,
      running: false,
      result: null,
    });
  };

  const executePendingCommand = async () => {
    if (!pendingCmd) return;
    setPendingCmd((p) => (p ? { ...p, running: true } : null));
    try {
      const res =
        pendingCmd.mode === "action" && pendingCmd.action
          ? await api.executeAction(pendingCmd.label, pendingCmd.action)
          : pendingCmd.fixIssue?.fix
          ? await api.applyDoctorFix(pendingCmd.fixIssue.fix.fix)
          : null;

      setPendingCmd((p) => (p ? { ...p, running: false, result: res } : null));
      await refreshList();
      if (selectedLabel) await refreshDetail(selectedLabel);
      if (mainMode === "doctor") await runDoctorScan();
    } catch (e) {
      setPendingCmd((p) =>
        p
          ? {
              ...p,
              running: false,
              result: {
                ok: false,
                commands: [],
                stdout: "",
                stderr: errorMessage(e),
                exitCode: 1,
                explanationZh: null,
                explanationEn: null,
              },
            }
          : null
      );
    }
  };

  const openDoctorMode = () => {
    setMainMode("doctor");
    void runDoctorScan();
  };

  const detailParsedLabel = detail
    ? splitJobLabel(detail.summary.label)
    : null;

  return (
    <div
      className="flex h-screen w-screen overflow-hidden"
      style={{ background: "var(--surface-canvas)", color: "var(--ink-primary)" }}
    >
      {/* Left macOS Sidebar */}
      <aside
        className="mac-hairline-r flex w-[284px] shrink-0 flex-col"
        style={{ background: "var(--surface-sidebar)" }}
      >
        {/* Aligned 48px Titlebar (Traffic Lights Clearance) */}
        <div
          data-tauri-drag-region
          className="mac-hairline-b flex h-12 shrink-0 items-center justify-between pr-2.5 pl-[78px]"
        >
          <span
            data-tauri-drag-region
            className="text-[12.5px] font-semibold tracking-tight text-[var(--ink-secondary)]"
          >
            LaunchDock
          </span>
          <div className="flex items-center gap-0.5">
            <button
              onClick={cycleTheme}
              className="rounded-md p-1.5 text-[var(--ink-muted)] transition hover:bg-[var(--hover-bg)] hover:text-[var(--ink-primary)]"
              title={`Theme: ${theme}`}
            >
              {theme === "dark" ? (
                <Moon className="h-3.5 w-3.5" />
              ) : theme === "light" ? (
                <Sun className="h-3.5 w-3.5" />
              ) : (
                <Monitor className="h-3.5 w-3.5" />
              )}
            </button>
            <button
              onClick={() => void handleToggleLocale()}
              className="rounded-md px-1.5 py-1 text-[11px] font-medium text-[var(--ink-muted)] transition hover:bg-[var(--hover-bg)] hover:text-[var(--ink-primary)]"
              title="Switch language"
            >
              {locale === "zh" ? "EN" : "中"}
            </button>
            <button
              onClick={() => void handleManualRefresh()}
              className="rounded-md p-1.5 text-[var(--ink-muted)] transition hover:bg-[var(--hover-bg)] hover:text-[var(--ink-primary)]"
              title={t(locale, "refresh")}
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${refreshing ? "animate-spin" : ""}`}
              />
            </button>
          </div>
        </div>

        {/* Search & Compact 3-Segment Filter */}
        <div className="space-y-2.5 px-3 pt-3 pb-2.5">
          <div className="relative">
            <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-[var(--ink-muted)]" />
            <input
              ref={searchRef}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={
                locale === "zh" ? "搜索任务…" : "Filter agents…"
              }
              className="mac-input w-full rounded-lg py-1.5 pr-11 pl-8 text-xs"
            />
            {search ? (
              <button
                onClick={() => setSearch("")}
                className="absolute top-1/2 right-2 -translate-y-1/2 rounded p-0.5 text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
              >
                <X className="h-3 w-3" />
              </button>
            ) : (
              <kbd
                className="pointer-events-none absolute top-1/2 right-2 -translate-y-1/2 rounded px-1.5 py-0.5 font-mono text-[10px] text-[var(--ink-muted)]"
                style={{
                  background: "var(--surface-elevated)",
                  border: "1px solid var(--border-hairline)",
                }}
              >
                ⌘K
              </kbd>
            )}
          </div>

          <div className="flex justify-center">
            <SegmentedControl
              size="sm"
              value={filter}
              onChange={setFilter}
              options={[
                { value: "all", label: t(locale, "all"), count: counts.all },
                {
                  value: "active",
                  label: locale === "zh" ? "正常" : "Active",
                  count: counts.active,
                },
                {
                  value: "issues",
                  label: t(locale, "issues"),
                  count: counts.issues,
                },
              ]}
            />
          </div>
        </div>

        {/* Job List */}
        <div className="flex-1 overflow-auto px-2 pb-2">
          {filteredJobs.length === 0 ? (
            <div className="px-4 py-12 text-center text-xs text-[var(--ink-muted)]">
              {jobs.length === 0
                ? t(locale, "noJobsTitle")
                : locale === "zh"
                ? "无匹配任务"
                : "No matching agents"}
            </div>
          ) : (
            <div className="space-y-0.5">
              {filteredJobs.map((job) => {
                const selected =
                  mainMode === "job" && selectedLabel === job.label;
                const parsed = splitJobLabel(job.label);
                return (
                  <button
                    key={job.plistPath}
                    onClick={() => {
                      setMainMode("job");
                      setSelectedLabel(job.label);
                    }}
                    className={`group relative flex w-full items-start gap-2.5 rounded-xl px-2.5 py-2 text-left transition-colors ${
                      selected
                        ? ""
                        : "hover:bg-[var(--hover-bg)]"
                    }`}
                    style={
                      selected
                        ? {
                            background: "var(--select-bg)",
                            boxShadow:
                              "inset 0 0 0 1px var(--border-hairline)",
                          }
                        : undefined
                    }
                  >
                    <div className="mt-[5px]">
                      <StatusDot
                        status={job.status}
                        pulse={job.status === "running"}
                      />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-1.5">
                        <span className="truncate text-[12.5px] font-medium tracking-tight text-[var(--ink-primary)]">
                          {parsed.name}
                        </span>
                        <div className="flex shrink-0 items-center gap-1">
                          {job.pinned && (
                            <Pin className="h-3 w-3 text-blue-500" />
                          )}
                          {job.issueCount > 0 && (
                            <AlertTriangle
                              className={`h-3 w-3 ${
                                job.errorIssueCount > 0
                                  ? "text-rose-500"
                                  : "text-amber-500"
                              }`}
                            />
                          )}
                          {job.pid ? (
                            <span
                              className="rounded px-1 py-0.5 font-mono text-[10px] text-[var(--ink-secondary)] tabular-nums"
                              style={{ background: "var(--surface-elevated)" }}
                            >
                              {job.pid}
                            </span>
                          ) : job.status === "failed" &&
                            job.lastExitCode !== null ? (
                            <span className="rounded bg-rose-500/12 px-1 py-0.5 font-mono text-[10px] text-rose-600 tabular-nums dark:text-rose-400">
                              {job.lastExitCode}
                            </span>
                          ) : null}
                        </div>
                      </div>

                      <div className="mt-0.5 flex items-center justify-between gap-1.5 text-[11px] text-[var(--ink-muted)]">
                        <span className="truncate">
                          {job.status === "invalidConfig"
                            ? parsed.namespace ?? job.fileName
                            : locale === "zh"
                            ? job.schedule.zh
                            : job.schedule.en}
                        </span>
                        {parsed.namespace && job.status !== "invalidConfig" && (
                          <span className="shrink-0 font-mono text-[10px] opacity-65">
                            {parsed.namespace}
                          </span>
                        )}
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Clean Sidebar Footer */}
        <div className="mac-hairline-t space-y-2 p-2.5">
          <div className="grid grid-cols-2 gap-1.5">
            <button
              onClick={() => setShowNewJob(true)}
              className="mac-btn-primary inline-flex items-center justify-center gap-1 rounded-lg px-2.5 py-1.5 text-xs font-medium"
            >
              <Plus className="h-3.5 w-3.5" />
              {t(locale, "newJob")}
            </button>
            <button
              onClick={openDoctorMode}
              className={`mac-btn inline-flex items-center justify-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium ${
                mainMode === "doctor"
                  ? "ring-1 ring-blue-500/40"
                  : ""
              }`}
            >
              <Stethoscope className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
              <span>{locale === "zh" ? "诊断" : "Doctor"}</span>
              {counts.issues > 0 && (
                <span className="rounded-full bg-rose-500 px-1.5 py-[1px] font-mono text-[10px] font-semibold text-white tabular-nums">
                  {counts.issues}
                </span>
              )}
            </button>
          </div>
          <div className="flex items-center justify-between px-1 font-mono text-[10px] text-[var(--ink-muted)] tabular-nums">
            <span>~/Library/LaunchAgents</span>
            <span>
              {listResp ? `gui/${listResp.uid} · ${listResp.refreshedAt}` : "…"}
            </span>
          </div>
        </div>
      </aside>

      {/* Right Main Workspace */}
      <main className="flex min-w-0 flex-1 flex-col overflow-hidden">
        {globalError && (
          <div className="flex items-center justify-between border-b border-rose-500/20 bg-rose-500/10 px-5 py-2 text-xs text-rose-700 dark:text-rose-200">
            <span className="truncate">{globalError}</span>
            <button
              onClick={() => setGlobalError(null)}
              className="ml-2 font-medium underline"
            >
              {t(locale, "close")}
            </button>
          </div>
        )}

        {mainMode === "doctor" ? (
          <DoctorView
            issues={doctorIssues}
            totalJobs={jobs.length}
            loading={doctorLoading}
            locale={locale}
            onRescan={() => void runDoctorScan()}
            onSelectJob={(label) => {
              setMainMode("job");
              setSelectedLabel(label);
              setDetailTab("overview");
            }}
            onTriggerFix={openDoctorFixPreview}
          />
        ) : !detail || !detailParsedLabel ? (
          <div
            data-tauri-drag-region
            className="flex flex-1 flex-col items-center justify-center p-8 text-center"
          >
            <p className="text-sm font-medium text-[var(--ink-secondary)]">
              {jobs.length === 0
                ? t(locale, "noJobsTitle")
                : t(locale, "selectJobHint")}
            </p>
            {jobs.length === 0 && (
              <p className="mt-1.5 max-w-sm text-xs text-[var(--ink-muted)]">
                {t(locale, "noJobsDesc")}
              </p>
            )}
          </div>
        ) : (
          <>
            {/* Aligned 48px Unified Top Toolbar */}
            <header
              data-tauri-drag-region
              className="mac-hairline-b flex h-12 shrink-0 items-center justify-between gap-3 px-5"
            >
              <SegmentedControl
                value={detailTab}
                onChange={setDetailTab}
                options={[
                  {
                    value: "overview",
                    label: t(locale, "overview"),
                    icon: <Info className="h-3.5 w-3.5" />,
                  },
                  {
                    value: "logs",
                    label: t(locale, "logs"),
                    icon: <FileText className="h-3.5 w-3.5" />,
                  },
                  {
                    value: "edit",
                    label: t(locale, "edit"),
                    icon: <Settings2 className="h-3.5 w-3.5" />,
                  },
                ]}
              />

              {/* Cohesive Monochrome macOS Action Toolbar */}
              <div className="flex items-center gap-1.5">
                {detail.summary.status !== "invalidConfig" &&
                  (detail.summary.loaded ? (
                    <>
                      <button
                        onClick={() =>
                          void openActionPreview(detail.summary.label, "start")
                        }
                        className="mac-btn-primary inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-xs font-medium"
                      >
                        <Play className="h-3 w-3" />
                        {t(locale, "start")}
                      </button>
                      {detail.summary.pid && (
                        <button
                          onClick={() =>
                            void openActionPreview(detail.summary.label, "stop")
                          }
                          className="mac-btn inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs font-medium text-rose-600 dark:text-rose-400"
                        >
                          <Square className="h-3 w-3" />
                          {t(locale, "stop")}
                        </button>
                      )}
                      <button
                        onClick={() =>
                          void openActionPreview(
                            detail.summary.label,
                            "restart"
                          )
                        }
                        className="mac-btn inline-flex items-center gap-1 rounded-lg px-2 py-1 text-xs font-medium"
                        title={t(locale, "restart")}
                      >
                        <RotateCw className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
                        <span className="hidden lg:inline">
                          {t(locale, "restart")}
                        </span>
                      </button>
                      <button
                        onClick={() =>
                          void openActionPreview(detail.summary.label, "unload")
                        }
                        className="mac-btn inline-flex items-center gap-1 rounded-lg px-2 py-1 text-xs font-medium"
                        title={t(locale, "unload")}
                      >
                        <Download className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
                        <span className="hidden lg:inline">
                          {t(locale, "unload")}
                        </span>
                      </button>
                    </>
                  ) : (
                    <button
                      onClick={() =>
                        void openActionPreview(detail.summary.label, "load")
                      }
                      className="mac-btn-primary inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-xs font-medium"
                    >
                      <Upload className="h-3 w-3" />
                      {t(locale, "load")}
                    </button>
                  ))}

                {detail.summary.status !== "invalidConfig" &&
                  (detail.summary.disabled ? (
                    <button
                      onClick={() =>
                        void openActionPreview(detail.summary.label, "enable")
                      }
                      className="mac-btn inline-flex items-center gap-1 rounded-lg px-2 py-1 text-xs font-medium"
                      title={t(locale, "enable")}
                    >
                      <Power className="h-3.5 w-3.5 text-emerald-500" />
                      <span className="hidden xl:inline">
                        {t(locale, "enable")}
                      </span>
                    </button>
                  ) : (
                    <button
                      onClick={() =>
                        void openActionPreview(detail.summary.label, "disable")
                      }
                      className="mac-btn inline-flex items-center gap-1 rounded-lg px-2 py-1 text-xs font-medium"
                      title={t(locale, "disable")}
                    >
                      <PowerOff className="h-3.5 w-3.5 text-[var(--ink-secondary)]" />
                      <span className="hidden xl:inline">
                        {t(locale, "disable")}
                      </span>
                    </button>
                  ))}

                <button
                  onClick={() => void handleTogglePin(detail.summary.label)}
                  className={`mac-btn rounded-lg p-1.5 ${
                    detail.summary.pinned
                      ? "text-blue-600 dark:text-blue-400"
                      : "text-[var(--ink-secondary)]"
                  }`}
                  title={
                    detail.summary.pinned ? t(locale, "unpin") : t(locale, "pin")
                  }
                >
                  {detail.summary.pinned ? (
                    <PinOff className="h-3.5 w-3.5" />
                  ) : (
                    <Pin className="h-3.5 w-3.5" />
                  )}
                </button>
              </div>
            </header>

            {/* Scrollable Workspace Body */}
            <div className="flex-1 overflow-auto px-6 pt-5 pb-6">
              <div
                className={`mx-auto flex flex-col ${
                  detailTab === "logs" ? "h-full max-w-5xl" : "max-w-4xl"
                }`}
              >
                {/* Clean Hero Header */}
                <div className="mb-5 flex flex-wrap items-start justify-between gap-3">
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2.5">
                      <h1 className="truncate text-[19px] font-semibold tracking-tight">
                        {detailParsedLabel.name}
                      </h1>
                      <StatusBadge
                        status={detail.summary.status}
                        pid={detail.summary.pid}
                        lastExitCode={detail.summary.lastExitCode}
                        locale={locale}
                      />
                    </div>
                    <div className="mt-1 flex flex-wrap items-center gap-2 text-xs text-[var(--ink-muted)]">
                      <span className="font-mono text-[11.5px]">
                        {detail.summary.label}
                      </span>
                      <CopyButton text={detail.summary.label} />
                      <span className="opacity-35">·</span>
                      <span
                        className="truncate font-mono text-[11px]"
                        title={detail.summary.plistPath}
                      >
                        {shortenHomePath(detail.summary.plistPath)}
                      </span>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5">
                    <button
                      onClick={() =>
                        void api.revealInFinder(detail.summary.plistPath)
                      }
                      className="mac-btn inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-[11.5px] font-medium text-[var(--ink-secondary)]"
                    >
                      <FolderOpen className="h-3.5 w-3.5" />
                      Finder
                    </button>
                    <button
                      onClick={() =>
                        void api.openInDefaultEditor(detail.summary.plistPath)
                      }
                      className="mac-btn inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-[11.5px] font-medium text-[var(--ink-secondary)]"
                    >
                      <ExternalLink className="h-3.5 w-3.5" />
                      {locale === "zh" ? "外部打开" : "Open"}
                    </button>
                  </div>
                </div>

                {/* Tab Content */}
                <div className={detailTab === "logs" ? "min-h-0 flex-1" : ""}>
                  {detailTab === "overview" && (
                    <OverviewTab
                      detail={detail}
                      locale={locale}
                      onTriggerFix={openDoctorFixPreview}
                      onOpenLogs={() => setDetailTab("logs")}
                    />
                  )}
                  {detailTab === "logs" && (
                    <LogsTab detail={detail} locale={locale} />
                  )}
                  {detailTab === "edit" && (
                    <EditTab
                      detail={detail}
                      locale={locale}
                      onSaved={() => {
                        void refreshList();
                        void refreshDetail(detail.summary.label);
                      }}
                    />
                  )}
                </div>
              </div>
            </div>
          </>
        )}
      </main>

      {/* Transparent Command Confirmation Modal */}
      {pendingCmd && (
        <CommandPreviewModal
          locale={locale}
          title={
            pendingCmd.mode === "fix" ? t(locale, "confirmFixTitle") : undefined
          }
          preview={pendingCmd.preview}
          customCommands={
            pendingCmd.fixIssue?.fix
              ? [pendingCmd.fixIssue.fix.previewCommand]
              : undefined
          }
          customSummary={
            pendingCmd.fixIssue
              ? locale === "zh"
                ? pendingCmd.fixIssue.detailZh
                : pendingCmd.fixIssue.detailEn
              : undefined
          }
          running={pendingCmd.running}
          result={pendingCmd.result}
          onConfirm={() => void executePendingCommand()}
          onClose={() => setPendingCmd(null)}
        />
      )}

      {/* New Job Sheet */}
      {showNewJob && (
        <NewJobModal
          locale={locale}
          onCreated={(newLabel) => {
            setMainMode("job");
            setSelectedLabel(newLabel);
            setDetailTab("overview");
            void refreshList();
          }}
          onClose={() => setShowNewJob(false)}
        />
      )}
    </div>
  );
}
