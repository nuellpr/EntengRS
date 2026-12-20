import { useState } from "react";
import { RotateCcw, RefreshCw, ShieldCheck, History, Terminal } from "lucide-react";
import type {
  Language,
  RestorePointEntry,
  SessionActionDetailDto,
  SessionRecord,
} from "../lib/tauri";
import { t, localizeHealthLabel } from "../lib/i18n";

interface ScanSummaryFinding {
  id?: string;
  title?: string;
  detail?: string;
  severity?: string;
}

interface ScanSummaryRecommendation {
  title?: string;
  rationale?: string;
}

interface ScanSummary {
  score?: number;
  status?: string;
  findings?: ScanSummaryFinding[] | number;
  recommendations?: ScanSummaryRecommendation[];
  ram_used_mb?: number;
  ram_total_mb?: number;
  startup_count?: number;
  uwp_count?: number;
}

function ScanSummaryCard({ lang, summary }: { lang: Language; summary: ScanSummary }) {
  const findings = Array.isArray(summary.findings) ? summary.findings : null;
  const recommendations = Array.isArray(summary.recommendations) ? summary.recommendations : [];
  return (
    <div
      className="rounded-2xl border p-4 space-y-3"
      style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
    >
      <div>
        <div className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
          {t(lang, "restoreScanSummaryTitle")}
        </div>
        {typeof summary.score === "number" && (
          <div className="mt-1 text-xs font-semibold text-sky-400">
            {t(lang, "restoreScanScore", {
              score: summary.score,
              status: localizeHealthLabel(lang, summary.status ?? ""),
            })}
          </div>
        )}
        {(typeof summary.ram_used_mb === "number" ||
          typeof summary.startup_count === "number" ||
          typeof summary.uwp_count === "number") && (
          <div className="mt-1 text-[11px]" style={{ color: "var(--text-muted)" }}>
            {t(lang, "restoreScanMetrics", {
              used: summary.ram_used_mb ?? 0,
              total: summary.ram_total_mb ?? 0,
              startup: summary.startup_count ?? 0,
              uwp: summary.uwp_count ?? 0,
            })}
          </div>
        )}
      </div>

      <div className="space-y-1.5">
        <div className="text-[11px] font-bold uppercase" style={{ color: "var(--text-muted)" }}>
          {t(lang, "restoreScanFindings", { count: findings ? findings.length : 0 })}
        </div>
        {!findings || findings.length === 0 ? (
          <div className="text-xs" style={{ color: "var(--text-secondary)" }}>
            {t(lang, "restoreScanNoFindings")}
          </div>
        ) : (
          findings.map((f, idx) => {
            const color =
              f.severity === "Critical" ? "#ef4444" : f.severity === "Warning" ? "#f59e0b" : "#38bdf8";
            return (
              <div key={f.id ?? idx} className="rounded-xl border px-3 py-2" style={{ borderColor: "var(--border-color)" }}>
                <div className="flex items-center gap-2">
                  <span
                    className="rounded-full px-2 py-0.5 text-[10px] font-bold"
                    style={{ backgroundColor: `${color}22`, color }}
                  >
                    {f.severity ?? "Info"}
                  </span>
                  <span className="text-xs font-semibold" style={{ color: "var(--text-primary)" }}>
                    {f.title ?? f.id ?? "-"}
                  </span>
                </div>
                {f.detail && (
                  <div className="mt-1 text-[11px]" style={{ color: "var(--text-secondary)" }}>
                    {f.detail}
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>

      {recommendations.length > 0 && (
        <div className="space-y-1">
          <div className="text-[11px] font-bold uppercase" style={{ color: "var(--text-muted)" }}>
            {t(lang, "restoreScanRecommendations")}
          </div>
          {recommendations.map((rec, idx) => (
            <div key={idx} className="text-xs" style={{ color: "var(--text-secondary)" }}>
              • {rec.title ?? "-"}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

interface RestoreHistoryProps {
  lang: Language;
  sessions: SessionRecord[];
  restorePoints: RestorePointEntry[];
  onRefresh: () => Promise<void>;
  onSelectSession: (sessionId: number) => Promise<SessionActionDetailDto[]>;
  onRollbackAction: (actionId: number) => Promise<void>;
  onCreateRestorePoint: (desc: string) => Promise<void>;
}

export function RestoreHistory({
  lang,
  sessions,
  restorePoints,
  onRefresh,
  onSelectSession,
  onRollbackAction,
  onCreateRestorePoint,
}: RestoreHistoryProps) {
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [details, setDetails] = useState<SessionActionDetailDto[]>([]);
  const [creatingRp, setCreatingRp] = useState(false);

  const pickSession = async (sid: number) => {
    setSelectedId(sid);
    const d = await onSelectSession(sid);
    setDetails(d);
  };

  const selectedSession = sessions.find((s) => s.id === selectedId) ?? null;
  let scanSummary: ScanSummary | null = null;
  if (selectedSession?.kind === "scan") {
    try {
      scanSummary = JSON.parse(selectedSession.summary_json) as ScanSummary;
    } catch {
      scanSummary = null;
    }
  }

  return (
    <div className="space-y-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold tracking-tight" style={{ color: "var(--text-primary)" }}>
            {t(lang, "restoreTitle")}
          </h1>
          <p className="mt-1 text-sm" style={{ color: "var(--text-secondary)" }}>
            {t(lang, "restoreSubtitle")}
          </p>
        </div>
        <div className="flex gap-2">
          <button
            onClick={onRefresh}
            className="inline-flex items-center gap-1.5 rounded-xl border px-3.5 py-2 text-xs font-semibold cursor-pointer"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: "var(--border-color)",
              color: "var(--text-primary)",
            }}
          >
            <RefreshCw className="h-3.5 w-3.5" />
            {t(lang, "restoreRefresh")}
          </button>
          <button
            disabled={creatingRp}
            onClick={async () => {
              setCreatingRp(true);
              try {
                await onCreateRestorePoint("EntengRS Manual Restore Point");
              } finally {
                setCreatingRp(false);
              }
            }}
            className="inline-flex items-center gap-1.5 rounded-xl px-4 py-2 text-xs font-semibold text-white cursor-pointer disabled:opacity-50"
            style={{ backgroundColor: "var(--accent)" }}
          >
            <ShieldCheck className="h-3.5 w-3.5" />
            {creatingRp ? t(lang, "restoreCreating") : t(lang, "restoreCreateBtn")}
          </button>
        </div>
      </header>

      {/* Master-Detail History */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <div className="space-y-2.5">
          <h2 className="text-sm font-bold" style={{ color: "var(--text-primary)" }}>
            {t(lang, "restoreSessionList", { count: sessions.length })}
          </h2>
          {sessions.length === 0 ? (
            <div
              className="rounded-2xl border p-5 text-xs"
              style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)", color: "var(--text-secondary)" }}
            >
              {t(lang, "restoreNoSessions")}
            </div>
          ) : (
            <div className="max-h-[420px] space-y-2 overflow-auto pr-1">
              {sessions.map((s) => {
                const active = selectedId === s.id;
                const badgeColor =
                  s.status === "succeeded"
                    ? "#22c58b"
                    : s.status === "failed"
                      ? "#ef4444"
                      : "#f59e0b";
                return (
                  <button
                    key={s.id}
                    onClick={() => pickSession(s.id)}
                    className="w-full rounded-2xl border p-4 text-left transition cursor-pointer"
                    style={{
                      backgroundColor: active ? "var(--bg-elevated)" : "var(--bg-card)",
                      borderColor: active ? badgeColor : "var(--border-color)",
                    }}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2 text-sm font-semibold" style={{ color: "var(--text-primary)" }}>
                        <History className="h-4 w-4" style={{ color: badgeColor }} />
                        #{s.id} • {s.kind}
                      </div>
                      <span
                        className="rounded-full px-2.5 py-0.5 text-[11px] font-bold"
                        style={{ backgroundColor: `${badgeColor}22`, color: badgeColor }}
                      >
                        {s.status}
                      </span>
                    </div>
                    <div className="mt-1.5 text-[11px] font-mono" style={{ color: "var(--text-muted)" }}>
                      {s.started_at}
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        <div className="space-y-2.5">
          <h2 className="text-sm font-bold" style={{ color: "var(--text-primary)" }}>
            {t(lang, "restoreDetailTitle")}
          </h2>
          {details.length === 0 && scanSummary ? (
            <ScanSummaryCard lang={lang} summary={scanSummary} />
          ) : details.length === 0 ? (
            <div
              className="rounded-2xl border p-5 text-xs"
              style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)", color: "var(--text-secondary)" }}
            >
              {t(lang, "restoreNoDetail")}
            </div>
          ) : (
            <div className="space-y-3">
              {details.map((item) => (
                <div
                  key={item.action.id}
                  className="rounded-2xl border p-4 space-y-3"
                  style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <div className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
                        {item.action.action_key}
                      </div>
                      <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                        {t(lang, "restoreStatusBackups", {
                          status: item.action.status,
                          count: item.backups.length,
                        })}
                      </div>
                    </div>
                    {item.can_direct_rollback && (
                      <button
                        onClick={async () => {
                          await onRollbackAction(item.action.id);
                          if (selectedId !== null) {
                            await pickSession(selectedId);
                          }
                        }}
                        className="inline-flex items-center gap-1 rounded-lg px-3 py-1.5 text-xs font-semibold text-white cursor-pointer"
                        style={{ backgroundColor: "var(--accent)" }}
                      >
                        <RotateCcw className="h-3.5 w-3.5" />
                        {t(lang, "rollback")}
                      </button>
                    )}
                    {!item.can_direct_rollback &&
                      item.recovery_mode === "WindowsRecoveryGuided" &&
                      item.action.status === "succeeded" && (
                        <button
                          onClick={async () => {
                            await onRollbackAction(item.action.id);
                            if (selectedId !== null) {
                              await pickSession(selectedId);
                            }
                          }}
                          className="inline-flex items-center gap-1 rounded-lg border px-3 py-1.5 text-xs font-semibold cursor-pointer"
                          style={{
                            backgroundColor: "var(--bg-elevated)",
                            borderColor: "var(--border-color)",
                            color: "var(--text-primary)",
                          }}
                        >
                          <ShieldCheck className="h-3.5 w-3.5" />
                          {t(lang, "restoreGuidedBtn")}
                        </button>
                      )}
                  </div>

                  {item.events.length > 0 && (
                    <div
                      className="rounded-xl border p-3 font-mono text-[11px] text-slate-300 space-y-1"
                      style={{ backgroundColor: "var(--bg-console)", borderColor: "var(--border-color)" }}
                    >
                      <div className="flex items-center gap-1.5 text-slate-400 mb-1">
                        <Terminal className="h-3 w-3" />
                        <span>{t(lang, "restoreEventLog")}</span>
                      </div>
                      {item.events.map((ev) => (
                        <div key={ev.id}>
                          [{ev.level}] {ev.message}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Windows System Restore Points */}
      <section className="space-y-3">
        <h2 className="text-sm font-bold" style={{ color: "var(--text-primary)" }}>
          Windows System Restore Points ({restorePoints.length})
        </h2>
        <div
          className="overflow-hidden rounded-2xl border"
          style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
        >
          {restorePoints.length === 0 ? (
            <div className="p-4 text-xs" style={{ color: "var(--text-secondary)" }}>
              {t(lang, "restoreNoRestorePoints")}
            </div>
          ) : (
            <table className="w-full text-left text-xs">
              <thead
                className="border-b text-[11px] uppercase"
                style={{ backgroundColor: "var(--bg-elevated)", borderColor: "var(--border-color)", color: "var(--text-muted)" }}
              >
                <tr>
                  <th className="px-4 py-2.5">{t(lang, "restoreColSeq")}</th>
                  <th className="px-4 py-2.5">{t(lang, "restoreColDesc")}</th>
                  <th className="px-4 py-2.5">{t(lang, "restoreColTime")}</th>
                </tr>
              </thead>
              <tbody className="divide-y" style={{ borderColor: "var(--border-color)" }}>
                {restorePoints.map((rp) => (
                  <tr key={rp.sequence_number}>
                    <td className="px-4 py-2.5 font-mono" style={{ color: "var(--text-muted)" }}>
                      #{rp.sequence_number}
                    </td>
                    <td className="px-4 py-2.5 font-medium" style={{ color: "var(--text-primary)" }}>
                      {rp.description}
                    </td>
                    <td className="px-4 py-2.5 font-mono" style={{ color: "var(--text-secondary)" }}>
                      {rp.creation_time}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </section>
    </div>
  );
}
