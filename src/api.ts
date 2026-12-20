import { invoke } from "@tauri-apps/api/core";
import type {
  ActionResult,
  AppPrefs,
  BackupEntry,
  CommandPreview,
  CreateJobRequest,
  DoctorFixKind,
  DoctorIssue,
  EditableJobConfig,
  JobAction,
  JobDetail,
  JobListResponse,
  LogChunk,
  LogStream,
  PlistDiffPreview,
  SaveResult,
} from "./types";

export const api = {
  listJobs: () => invoke<JobListResponse>("list_jobs"),
  getJobDetail: (label: string) => invoke<JobDetail>("get_job_detail", { label }),
  previewAction: (label: string, action: JobAction) =>
    invoke<CommandPreview>("preview_action", { label, action }),
  executeAction: (label: string, action: JobAction) =>
    invoke<ActionResult>("execute_action", { label, action }),
  readJobLogs: (label: string, stream: LogStream, offset?: number) =>
    invoke<LogChunk>("read_job_logs", { label, stream, offset: offset ?? null }),
  previewJobSave: (label: string, config: EditableJobConfig) =>
    invoke<PlistDiffPreview>("preview_job_save", { label, config }),
  saveJobConfig: (label: string, config: EditableJobConfig, reload: boolean) =>
    invoke<SaveResult>("save_job_config", { label, config, reload }),
  listJobBackups: (label: string) =>
    invoke<BackupEntry[]>("list_job_backups", { label }),
  restoreJobBackup: (label: string, backupFileName: string, reload: boolean) =>
    invoke<SaveResult>("restore_job_backup", { label, backupFileName, reload }),
  previewTemplateXml: (request: CreateJobRequest) =>
    invoke<string>("preview_template_xml", { request }),
  createJobFromTemplate: (request: CreateJobRequest) =>
    invoke<SaveResult>("create_job_from_template", { request }),
  runDoctorAll: () => invoke<DoctorIssue[]>("run_doctor_all"),
  applyDoctorFix: (fix: DoctorFixKind) =>
    invoke<ActionResult>("apply_doctor_fix", { fix }),
  getPrefs: () => invoke<AppPrefs>("get_prefs"),
  setPinnedJobs: (pinnedLabels: string[]) =>
    invoke<AppPrefs>("set_pinned_jobs", { pinnedLabels }),
  setLocale: (locale: "auto" | "zh" | "en") =>
    invoke<AppPrefs>("set_locale", { locale }),
  revealInFinder: (path: string) => invoke<void>("reveal_in_finder", { path }),
  openInDefaultEditor: (path: string) =>
    invoke<void>("open_in_default_editor", { path }),
};

export function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  try {
    return JSON.stringify(err);
  } catch {
    return String(err);
  }
}
