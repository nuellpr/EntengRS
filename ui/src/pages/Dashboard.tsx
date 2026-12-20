import { Activity, Play, ShieldCheck, Zap } from "lucide-react";
import {
  CpuChipIcon,
  DashboardIcon,
  DiskDriveIcon,
  IconTile,
  InventoryAppsIcon,
  RamModuleIcon,
} from "../components/ColoredIcons";
import { HealthGauge } from "../components/HealthGauge";
import type { Language, LiveTelemetryDto, ScanResultDto } from "../lib/tauri";
import { localizeHealthLabel, t } from "../lib/i18n";

interface DashboardProps {
  lang: Language;
  scan: ScanResultDto | null;
  liveTelemetry: LiveTelemetryDto | null;
  scanning: boolean;
  scanProgress: number;
  onScan: () => void;
  onPreviewAction: (actionKey: string, title: string, rationale: string) => void;
}

export function Dashboard({
  lang,
  scan,
  liveTelemetry,
  scanning,
  scanProgress,
  onScan,
  onPreviewAction,
}: DashboardProps) {
  const score = scan ? scan.report.score : null;
  const stageText =
    scanProgress < 25
      ? t(lang, "dashStage1")
      : scanProgress < 55
        ? t(lang, "dashStage2")
        : scanProgress < 85
          ? t(lang, "dashStage3")
          : scanProgress < 100
            ? t(lang, "dashStage4")
            : t(lang, "dashStage5");
  const label = scanning
    ? `${scanProgress}%`
    : scan
      ? localizeHealthLabel(lang, scan.report.status_label)
      : t(lang, "readyToScan");

  return (
    <div className="space-y-6 animate-page-in">
      <header className="flex items-center gap-3">
        <IconTile tone="sky" className="h-11 w-11">
          <DashboardIcon className="h-6 w-6" />
        </IconTile>
        <div>
          <h1 className="text-2xl font-bold tracking-tight" style={{ color: "var(--text-primary)" }}>
            {t(lang, "dashTitle")}
          </h1>
          <p className="mt-0.5 text-sm" style={{ color: "var(--text-secondary)" }}>
            {t(lang, "dashSubtitle")}
          </p>
        </div>
      </header>

      {/* Hero Banner */}
      <div
        className="relative overflow-hidden rounded-2xl border p-6"
        style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
      >
        <div
          className="pointer-events-none absolute -right-14 -top-14 h-48 w-48 rounded-full opacity-15 blur-2xl"
          style={{ backgroundColor: "var(--accent)" }}
        />
        <div className="flex flex-col sm:flex-row sm:items-center gap-6">
          <HealthGauge
            score={score}
            label={label}
            scanning={scanning}
            scanProgress={scanProgress}
            scanningLabel={t(lang, "scanningShort")}
          />

          <div className="flex-1 space-y-3">
            <div>
              <h2 className="text-lg font-bold" style={{ color: "var(--text-primary)" }}>
                {t(lang, "dashHealthTitle")}
              </h2>
              <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
                {scanning
                  ? stageText
                  : scan
                    ? scan.snapshot.os_version
                    : "Windows 10 (1903+) / Windows 11 64-bit"}
              </p>
            </div>

            <div className="flex flex-wrap items-center gap-3">
              <button
                onClick={onScan}
                disabled={scanning}
                className="inline-flex items-center gap-2 rounded-xl px-5 py-2.5 text-sm font-semibold text-white shadow-sm transition hover:opacity-95 disabled:opacity-60 cursor-pointer"
                style={{ backgroundColor: "var(--accent)" }}
              >
                <Play className="h-4 w-4 fill-current" />
                {scanning ? t(lang, "dashScanningPct", { pct: scanProgress }) : t(lang, "scanPc")}
              </button>

              <span className="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/15 px-3 py-1 text-xs font-semibold text-emerald-400">
                <ShieldCheck className="h-3.5 w-3.5" />
                {t(lang, "readOnlyBadge")}
              </span>

              {liveTelemetry && (
                <span className="inline-flex items-center gap-1.5 rounded-full bg-sky-500/15 px-3 py-1 text-xs font-semibold text-sky-400">
                  <span className="h-2 w-2 rounded-full bg-sky-400 animate-pulse" />
                  LIVE 1.5s
                </span>
              )}
            </div>

            {scanning && (
              <div className="pt-1 space-y-1.5">
                <div className="flex items-center justify-between text-xs font-semibold">
                  <span style={{ color: "var(--text-secondary)" }}>{stageText}</span>
                  <span className="font-mono text-sky-400">{scanProgress}%</span>
                </div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-slate-700/40">
                  <div
                    className="h-full rounded-full transition-all duration-150"
                    style={{
                      width: `${scanProgress}%`,
                      background: "linear-gradient(90deg, #38bdf8, #f26e22)",
                    }}
                  />
                </div>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Live Telemetry Strip (updates every 1.5s) */}
      {(liveTelemetry || scan) && (
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
          <MetricTile
            icon={CpuChipIcon}
            tone="sky"
            accent="#38bdf8"
            title="CPU"
            value={`${(liveTelemetry?.cpu_usage_percent ?? scan?.snapshot.cpu.usage_percent ?? 0).toFixed(1)}%`}
            sub={t(lang, "dashLogicalCores", {
              count: liveTelemetry?.logical_cores ?? scan?.snapshot.cpu.logical_cores ?? 1,
            })}
            fraction={(liveTelemetry?.cpu_usage_percent ?? scan?.snapshot.cpu.usage_percent ?? 0) / 100}
          />
          <MetricTile
            icon={RamModuleIcon}
            tone="orange"
            accent={
              (liveTelemetry?.ram_usage_percent ?? scan?.snapshot.memory.usage_percent ?? 0) >= 80
                ? "#ef4444"
                : "#f26e22"
            }
            title={t(lang, "dashMemTitle")}
            value={`${(liveTelemetry?.ram_usage_percent ?? scan?.snapshot.memory.usage_percent ?? 0).toFixed(1)}%`}
            sub={`${liveTelemetry?.ram_used_mb ?? scan?.snapshot.memory.used_mb ?? 0} / ${liveTelemetry?.ram_total_mb ?? scan?.snapshot.memory.total_mb ?? 0} MB`}
            fraction={(liveTelemetry?.ram_usage_percent ?? scan?.snapshot.memory.usage_percent ?? 0) / 100}
          />
          <MetricTile
            icon={DiskDriveIcon}
            tone="emerald"
            accent="#22c58b"
            title={`DISK ${liveTelemetry?.disk_mount ?? scan?.snapshot.disks[0]?.mount_point ?? "C:\\"}`}
            value={`${(liveTelemetry?.disk_available_gb ?? scan?.snapshot.disks[0]?.available_gb ?? 0).toFixed(1)} GB`}
            sub={t(lang, "dashDiskFree", {
              pct: (liveTelemetry?.disk_free_percent ?? scan?.snapshot.disks[0]?.free_percent ?? 0).toFixed(1),
            })}
            fraction={
              1 -
              (liveTelemetry?.disk_free_percent ?? scan?.snapshot.disks[0]?.free_percent ?? 0) / 100
            }
          />
          <MetricTile
            icon={InventoryAppsIcon}
            tone="violet"
            accent="#a855f7"
            title={t(lang, "dashInventory")}
            value={
              scan
                ? t(lang, "dashStartupCount", { count: scan.snapshot.startup_entries.length })
                : t(lang, "dashProcessCount", { count: liveTelemetry?.process_count ?? 0 })
            }
            sub={
              scan
                ? t(lang, "dashUwpProcessSummary", {
                    uwp: scan.snapshot.uwp_apps.length,
                    proc: liveTelemetry?.process_count ?? scan.snapshot.process_count,
                  })
                : t(lang, "dashInventoryHint")
            }
          />
        </div>
      )}

      {/* Capability Strip or Findings */}
      {!scan ? (
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          {[
            {
              icon: Activity,
              color: "#38bdf8",
              title: t(lang, "dashFeat1Title"),
              desc: t(lang, "dashFeat1Desc"),
            },
            {
              icon: Zap,
              color: "#f26e22",
              title: t(lang, "dashFeat2Title"),
              desc: t(lang, "dashFeat2Desc"),
            },
            {
              icon: ShieldCheck,
              color: "#22c58b",
              title: t(lang, "dashFeat3Title"),
              desc: t(lang, "dashFeat3Desc"),
            },
          ].map((item) => (
            <div
              key={item.title}
              className="rounded-2xl border p-5"
              style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
            >
              <div className="flex items-center gap-3">
                <div
                  className="flex h-9 w-9 items-center justify-center rounded-xl"
                  style={{ backgroundColor: `${item.color}20`, color: item.color }}
                >
                  <item.icon className="h-4 w-4" />
                </div>
                <h3 className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
                  {item.title}
                </h3>
              </div>
              <p className="mt-3 text-xs leading-relaxed" style={{ color: "var(--text-secondary)" }}>
                {item.desc}
              </p>
            </div>
          ))}
        </div>
      ) : (
        <>
          <section className="space-y-3">
            <h2 className="text-base font-bold" style={{ color: "var(--text-primary)" }}>
              {t(lang, "dashFindingsTitle", { count: scan.report.findings.length })}
            </h2>
            {scan.report.findings.length === 0 ? (
              <div
                className="rounded-2xl border p-5 text-sm text-emerald-400"
                style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
              >
                {t(lang, "dashNoFindings")}
              </div>
            ) : (
              <div className="space-y-3">
                {scan.report.findings.map((f) => {
                  const badgeColor =
                    f.severity === "Critical"
                      ? "#ef4444"
                      : f.severity === "Warning"
                        ? "#f59e0b"
                        : "#38bdf8";
                  const recs = scan.report.recommendations.filter((r) => r.finding_id === f.id);
                  return (
                    <div
                      key={f.id}
                      className="rounded-2xl border p-5 space-y-3"
                      style={{
                        backgroundColor: "var(--bg-card)",
                        borderColor: "var(--border-color)",
                      }}
                    >
                      <div className="flex items-center gap-2.5">
                        <span
                          className="rounded-full px-2.5 py-0.5 text-[11px] font-bold"
                          style={{ backgroundColor: `${badgeColor}22`, color: badgeColor }}
                        >
                          {f.severity}
                        </span>
                        <h3 className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
                          {f.title}
                        </h3>
                      </div>
                      <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                        {f.detail}
                      </p>
                      {recs.map((rec) => (
                        <div
                          key={rec.action_key + rec.finding_id}
                          className="flex flex-wrap items-center justify-between gap-3 rounded-xl border px-3.5 py-2.5"
                          style={{
                            backgroundColor: "var(--bg-elevated)",
                            borderColor: "var(--border-color)",
                          }}
                        >
                          <div>
                            <div className="text-xs font-semibold" style={{ color: "var(--text-primary)" }}>
                              {t(lang, "dashSuggestion", { title: rec.title })}
                            </div>
                            <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                              {rec.rationale}
                            </div>
                          </div>
                          <button
                            onClick={() => onPreviewAction(rec.action_key, rec.title, rec.rationale)}
                            className="rounded-lg border px-3 py-1.5 text-xs font-semibold cursor-pointer hover:opacity-90"
                            style={{
                              backgroundColor: "var(--bg-card)",
                              borderColor: "var(--border-color)",
                              color: "var(--text-primary)",
                            }}
                          >
                            {t(lang, "preview")}
                          </button>
                        </div>
                      ))}
                    </div>
                  );
                })}
              </div>
            )}
          </section>
        </>
      )}
    </div>
  );
}

function MetricTile({
  icon: Icon,
  tone,
  accent,
  title,
  value,
  sub,
  fraction,
}: {
  icon: typeof CpuChipIcon;
  tone: "sky" | "orange" | "emerald" | "violet";
  accent: string;
  title: string;
  value: string;
  sub: string;
  fraction?: number;
}) {
  return (
    <div
      className="card-interactive rounded-2xl border p-4 flex flex-col justify-between"
      style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
    >
      <div className="flex items-center justify-between">
        <span className="text-[11px] font-bold tracking-wider" style={{ color: "var(--text-muted)" }}>
          {title}
        </span>
        <IconTile tone={tone} className="h-8 w-8">
          <Icon className="h-4.5 w-4.5" />
        </IconTile>
      </div>
      <div className="mt-2">
        <div className="text-xl font-bold" style={{ color: "var(--text-primary)" }}>
          {value}
        </div>
        <div className="text-xs" style={{ color: "var(--text-secondary)" }}>
          {sub}
        </div>
      </div>
      {fraction !== undefined && (
        <div className="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-slate-700/30">
          <div
            className="h-full rounded-full transition-all"
            style={{
              width: `${Math.max(2, Math.min(100, fraction * 100))}%`,
              backgroundColor: accent,
            }}
          />
        </div>
      )}
    </div>
  );
}
