import { invoke } from "@tauri-apps/api/core";

export type Language = "Id" | "En";
export type ThemeMode = "Dark" | "Light";

export interface Preferences {
  language: Language;
  theme: ThemeMode;
}

export interface WindowsCapabilities {
  os_build: number;
  is_64bit: boolean;
  arch: string;
  available_tools: string[];
}

export interface AppInfoDto {
  version: string;
  arch: string;
  elevated: boolean;
  data_dir: string;
  capabilities: WindowsCapabilities;
  preferences: Preferences;
}

export interface StartupEntry {
  name: string;
  command: string;
  source: string;
  location: string;
}

export interface UwpAppInfo {
  name: string;
  package_full_name: string;
  publisher: string;
}

export interface DiskMetrics {
  mount_point: string;
  total_gb: number;
  available_gb: number;
  free_percent: number;
}

export interface SystemSnapshot {
  collected_at: string;
  os_version: string;
  cpu: { usage_percent: number; logical_cores: number; brand: string };
  memory: { total_mb: number; used_mb: number; available_mb: number; usage_percent: number };
  disks: DiskMetrics[];
  process_count: number;
  startup_entries: StartupEntry[];
  uwp_apps: UwpAppInfo[];
}

export interface Finding {
  id: string;
  title: string;
  detail: string;
  severity: "Info" | "Warning" | "Critical";
  impact_points: number;
}

export interface Recommendation {
  finding_id: string;
  action_key: string;
  title: string;
  rationale: string;
  reversible: boolean;
}

export interface HealthReport {
  score: number;
  status_label: string;
  findings: Finding[];
  recommendations: Recommendation[];
}

export interface ScanResultDto {
  snapshot: SystemSnapshot;
  report: HealthReport;
}

export interface LiveTelemetryDto {
  cpu_usage_percent: number;
  logical_cores: number;
  ram_used_mb: number;
  ram_total_mb: number;
  ram_usage_percent: number;
  disk_mount: string;
  disk_available_gb: number;
  disk_free_percent: number;
  process_count: number;
}

export interface ActionPreview {
  action_key: string;
  target_summary: string;
  initial_state: string;
  prerequisites: string[];
  expected_impact: string;
  requires_uac: boolean;
  may_require_reboot: boolean;
  recovery_mode: "DirectRollback" | "WindowsRecoveryGuided";
  recovery_method_label: string;
  required_backups: string[];
  state_fingerprint: string;
}

export interface TweakCatalogItem {
  id: string;
  title: string;
  description: string;
  category:
    | "Performance"
    | "Privacy"
    | "Gaming"
    | "Appearance"
    | "Network"
    | "Services"
    | "General";
  risk: "Safe" | "Balanced" | "Advanced";
  rollback_note: string;
  requires_admin: boolean;
  min_windows_build?: number;
  supported?: boolean;
  unsupported_reason?: string | null;
}

export interface CleanerCategoryScan {
  id: string;
  name: string;
  description: string;
  file_count: number;
  total_bytes: number;
  file_paths: string[];
}

export interface CleanupResult {
  action_id: number;
  files_moved: number;
  files_skipped?: number;
  bytes_reclaimed: number;
}

export type RepairProgress =
  | { Percentage: { percent: number; message: string } }
  | { Activity: { message: string } };

export interface IntegrityProgressPayload {
  progress: RepairProgress;
}

export interface RepairSummary {
  action_id: number;
  action_key: string;
  exit_code: number;
  succeeded: boolean;
  progress_events: RepairProgress[];
  summary: string;
  next_steps: string[];
}

export interface ActionExecutionDto {
  session_id: number;
  action_id: number;
  status: string;
  message: string;
}

export interface OptimizationMetrics {
  preset: "Safe" | "Balanced" | "MaxPerformance";
  ram_used_before_mb: number;
  ram_used_after_mb: number;
  ram_saved_mb: number;
  processes_before: number;
  processes_after: number;
  processes_reduced: number;
  disk_reclaimed_bytes: number;
  improvement_detected: boolean;
  summary_text: string;
}

export interface PresetBatchResultDto {
  preset: string;
  total: number;
  applied: number;
  failed: number;
  skipped_admin: number;
  messages: string[];
  metrics: OptimizationMetrics;
}

export interface DnsProvider {
  id: string;
  name: string;
  primary: string;
  secondary: string;
  description: string;
  features: string[];
  recommended: boolean;
}

export interface DnsPingResult {
  id: string;
  name: string;
  primary: string;
  latency_ms: number | null;
  reachable: boolean;
}

export interface PowerPlanInfo {
  guid: string;
  name: string;
  active: boolean;
}

export interface RestorePointEntry {
  sequence_number: number;
  description: string;
  creation_time: string;
}

export interface SessionRecord {
  id: number;
  kind: string;
  status: string;
  started_at: string;
  finished_at: string | null;
  summary_json: string;
}

export interface SessionActionDetailDto {
  action: {
    id: number;
    session_id: number;
    action_key: string;
    status: string;
    preview_json: string;
    result_json: string | null;
  };
  events: Array<{
    id: number;
    action_id: number;
    created_at: string;
    level: string;
    message: string;
  }>;
  backups: Array<{
    id: number;
    action_id: number;
    kind: string;
    locator: string;
    status: string;
  }>;
  can_direct_rollback: boolean;
  recovery_mode: "DirectRollback" | "WindowsRecoveryGuided" | null;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function callBackend<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw new Error(`Command '${cmd}' membutuhkan runtime Tauri desktop.`);
  }
  return invoke<T>(cmd, args);
}

export function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  const idx = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  return `${(bytes / Math.pow(1024, idx)).toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
}
