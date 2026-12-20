export type JobStatus =
  | "running"
  | "waiting"
  | "failed"
  | "disabled"
  | "notLoaded"
  | "invalidConfig";

export interface CalendarIntervalEntry {
  month: number | null;
  day: number | null;
  weekday: number | null;
  hour: number | null;
  minute: number | null;
}

export type KeepAliveSetting =
  | { kind: "unset" }
  | { kind: "always" }
  | { kind: "never" }
  | { kind: "conditional"; summary: string };

export interface EnvVarEntry {
  key: string;
  value: string;
}

export interface ScheduleSummary {
  zh: string;
  en: string;
  nextRunIso: string | null;
  nextRunDisplayZh: string | null;
  nextRunDisplayEn: string | null;
  triggers: string[];
}

export interface ExitCodeInfo {
  raw: string;
  code: number | null;
  signal: number | null;
  isError: boolean;
  zh: string;
  en: string;
}

export interface ServiceRuntimeDetail {
  loaded: boolean;
  state: string | null;
  jobState: string | null;
  pid: number | null;
  runs: number | null;
  lastExit: ExitCodeInfo | null;
  loadedPath: string | null;
  runIntervalSecs: number | null;
  minimumRuntimeSecs: number | null;
  exitTimeoutSecs: number | null;
  stdoutPath: string | null;
  stderrPath: string | null;
  properties: string[];
  inPenaltyBox: boolean;
  rawOutput: string;
}

export interface EditableJobConfig {
  label: string;
  program: string | null;
  programArguments: string[];
  runAtLoad: boolean;
  keepAlive: KeepAliveSetting;
  startInterval: number | null;
  startCalendarIntervals: CalendarIntervalEntry[];
  workingDirectory: string | null;
  standardOutPath: string | null;
  standardErrorPath: string | null;
  watchPaths: string[];
  environmentVariables: EnvVarEntry[];
  disabled: boolean | null;
  unknownKeys: string[];
  isBinaryPlist: boolean;
}

export interface JobSummary {
  label: string;
  plistPath: string;
  fileName: string;
  status: JobStatus;
  pid: number | null;
  lastExitCode: number | null;
  lastExitRaw: string | null;
  loaded: boolean;
  disabled: boolean;
  pinned: boolean;
  program: string | null;
  schedule: ScheduleSummary;
  parseError: string | null;
  issueCount: number;
  errorIssueCount: number;
}

export interface JobListResponse {
  uid: number;
  agentsDir: string;
  refreshedAt: string;
  jobs: JobSummary[];
  launchctlError: string | null;
}

export interface JobDetail {
  summary: JobSummary;
  config: EditableJobConfig | null;
  runtime: ServiceRuntimeDetail | null;
  rawPlistPreview: string | null;
  doctorIssues: DoctorIssue[];
  sameLogStream: boolean;
}

export type JobAction =
  | "start"
  | "stop"
  | "restart"
  | "load"
  | "unload"
  | "enable"
  | "disable"
  | "reload";

export interface CommandStep {
  program: string;
  args: string[];
  display: string;
}

export interface CommandPreview {
  action: JobAction;
  steps: CommandStep[];
  summaryZh: string;
  summaryEn: string;
}

export interface ActionResult {
  ok: boolean;
  commands: string[];
  stdout: string;
  stderr: string;
  exitCode: number | null;
  explanationZh: string | null;
  explanationEn: string | null;
}

export type LogStream = "stdout" | "stderr";

export interface LogChunk {
  path: string | null;
  exists: boolean;
  content: string;
  offset: number;
  fileSize: number;
  truncated: boolean;
  reset: boolean;
}

export interface PlistDiffPreview {
  plistPath: string;
  unifiedDiff: string;
  hasChanges: boolean;
  preservedUnknownKeys: string[];
  convertsFromBinary: boolean;
  backupDir: string;
}

export interface BackupEntry {
  fileName: string;
  path: string;
  createdAt: string;
  sizeBytes: number;
}

export interface SaveResult {
  ok: boolean;
  plistPath: string;
  backupPath: string | null;
  reloadResult: ActionResult | null;
  error: string | null;
}

export type TemplateKind =
  | "scheduledScript"
  | "loginItem"
  | "keepAliveService"
  | "folderWatcher";

export interface CreateJobRequest {
  template: TemplateKind;
  label: string;
  program: string;
  args: string[];
  workingDirectory: string | null;
  startInterval: number | null;
  startCalendarIntervals: CalendarIntervalEntry[];
  watchPaths: string[];
  standardOutPath: string | null;
  standardErrorPath: string | null;
  runAtLoad: boolean;
  keepAlive: boolean;
  loadAfterCreate: boolean;
}

export type DoctorSeverity = "error" | "warning";

export type DoctorFixKind =
  | { kind: "chmodExecutable"; path: string }
  | { kind: "removeQuarantine"; path: string }
  | { kind: "expandTilde"; plistPath: string }
  | { kind: "chmodPlist"; plistPath: string }
  | { kind: "createLogDir"; dirPath: string }
  | { kind: "bootstrapJob"; label: string; plistPath: string }
  | { kind: "reloadJob"; label: string; plistPath: string }
  | { kind: "bootoutJob"; label: string };

export interface DoctorFixAction {
  fix: DoctorFixKind;
  labelZh: string;
  labelEn: string;
  previewCommand: string;
}

export interface DoctorIssue {
  id: string;
  label: string;
  plistPath: string;
  code: string;
  severity: DoctorSeverity;
  titleZh: string;
  titleEn: string;
  detailZh: string;
  detailEn: string;
  fix: DoctorFixAction | null;
}

export interface AppPrefs {
  pinnedLabels: string[];
  locale: "auto" | "zh" | "en";
}
