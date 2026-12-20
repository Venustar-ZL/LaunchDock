use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum JobStatus {
    Running,
    Waiting,
    Failed,
    Disabled,
    NotLoaded,
    InvalidConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CalendarIntervalEntry {
    pub month: Option<i32>,
    pub day: Option<i32>,
    pub weekday: Option<i32>,
    pub hour: Option<i32>,
    pub minute: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum KeepAliveSetting {
    Unset,
    Always,
    Never,
    Conditional { summary: String },
}

impl Default for KeepAliveSetting {
    fn default() -> Self {
        Self::Unset
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EnvVarEntry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleSummary {
    pub zh: String,
    pub en: String,
    pub next_run_iso: Option<String>,
    pub next_run_display_zh: Option<String>,
    pub next_run_display_en: Option<String>,
    pub triggers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExitCodeInfo {
    pub raw: String,
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub is_error: bool,
    pub zh: String,
    pub en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServiceRuntimeDetail {
    pub loaded: bool,
    pub state: Option<String>,
    pub job_state: Option<String>,
    pub pid: Option<u32>,
    pub runs: Option<u64>,
    pub last_exit: Option<ExitCodeInfo>,
    pub loaded_path: Option<String>,
    pub run_interval_secs: Option<u64>,
    pub minimum_runtime_secs: Option<u64>,
    pub exit_timeout_secs: Option<u64>,
    pub stdout_path: Option<String>,
    pub stderr_path: Option<String>,
    pub properties: Vec<String>,
    pub in_penalty_box: bool,
    pub raw_output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct EditableJobConfig {
    pub label: String,
    pub program: Option<String>,
    pub program_arguments: Vec<String>,
    pub run_at_load: bool,
    pub keep_alive: KeepAliveSetting,
    pub start_interval: Option<u64>,
    pub start_calendar_intervals: Vec<CalendarIntervalEntry>,
    pub working_directory: Option<String>,
    pub standard_out_path: Option<String>,
    pub standard_error_path: Option<String>,
    pub watch_paths: Vec<String>,
    pub environment_variables: Vec<EnvVarEntry>,
    pub disabled: Option<bool>,
    pub unknown_keys: Vec<String>,
    pub is_binary_plist: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSummary {
    pub label: String,
    pub plist_path: String,
    pub file_name: String,
    pub status: JobStatus,
    pub pid: Option<u32>,
    pub last_exit_code: Option<i32>,
    pub last_exit_raw: Option<String>,
    pub loaded: bool,
    pub disabled: bool,
    pub pinned: bool,
    pub program: Option<String>,
    pub schedule: ScheduleSummary,
    pub parse_error: Option<String>,
    pub issue_count: usize,
    pub error_issue_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobListResponse {
    pub uid: u32,
    pub agents_dir: String,
    pub refreshed_at: String,
    pub jobs: Vec<JobSummary>,
    pub launchctl_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobDetail {
    pub summary: JobSummary,
    pub config: Option<EditableJobConfig>,
    pub runtime: Option<ServiceRuntimeDetail>,
    pub raw_plist_preview: Option<String>,
    pub doctor_issues: Vec<DoctorIssue>,
    pub same_log_stream: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum JobAction {
    Start,
    Stop,
    Restart,
    Load,
    Unload,
    Enable,
    Disable,
    Reload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandStep {
    pub program: String,
    pub args: Vec<String>,
    pub display: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandPreview {
    pub action: JobAction,
    pub steps: Vec<CommandStep>,
    pub summary_zh: String,
    pub summary_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub ok: bool,
    pub commands: Vec<String>,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub explanation_zh: Option<String>,
    pub explanation_en: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LogStream {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogChunk {
    pub path: Option<String>,
    pub exists: bool,
    pub content: String,
    pub offset: u64,
    pub file_size: u64,
    pub truncated: bool,
    pub reset: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlistDiffPreview {
    pub plist_path: String,
    pub unified_diff: String,
    pub has_changes: bool,
    pub preserved_unknown_keys: Vec<String>,
    pub converts_from_binary: bool,
    pub backup_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub file_name: String,
    pub path: String,
    pub created_at: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    pub ok: bool,
    pub plist_path: String,
    pub backup_path: Option<String>,
    pub reload_result: Option<ActionResult>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TemplateKind {
    ScheduledScript,
    LoginItem,
    KeepAliveService,
    FolderWatcher,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateJobRequest {
    pub template: TemplateKind,
    pub label: String,
    pub program: String,
    pub args: Vec<String>,
    pub working_directory: Option<String>,
    pub start_interval: Option<u64>,
    pub start_calendar_intervals: Vec<CalendarIntervalEntry>,
    pub watch_paths: Vec<String>,
    pub standard_out_path: Option<String>,
    pub standard_error_path: Option<String>,
    pub run_at_load: bool,
    pub keep_alive: bool,
    pub load_after_create: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DoctorSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DoctorFixKind {
    ChmodExecutable { path: String },
    RemoveQuarantine { path: String },
    ExpandTilde { plist_path: String },
    ChmodPlist { plist_path: String },
    CreateLogDir { dir_path: String },
    BootstrapJob { label: String, plist_path: String },
    ReloadJob { label: String, plist_path: String },
    BootoutJob { label: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DoctorFixAction {
    pub fix: DoctorFixKind,
    pub label_zh: String,
    pub label_en: String,
    pub preview_command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DoctorIssue {
    pub id: String,
    pub label: String,
    pub plist_path: String,
    pub code: String,
    pub severity: DoctorSeverity,
    pub title_zh: String,
    pub title_en: String,
    pub detail_zh: String,
    pub detail_en: String,
    pub fix: Option<DoctorFixAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppPrefs {
    pub pinned_labels: Vec<String>,
    pub locale: String,
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self {
            pinned_labels: Vec::new(),
            locale: "auto".to_string(),
        }
    }
}
