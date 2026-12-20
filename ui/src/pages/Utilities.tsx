import { useState } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { Shield, Wrench, CheckCircle2, RefreshCw, Wifi, FolderSync, Zap, Terminal } from "lucide-react";
import {
  isTauriRuntime,
  type IntegrityProgressPayload,
  type Language,
  type PowerPlanInfo,
  type RepairProgress,
  type RepairSummary,
} from "../lib/tauri";
import { t } from "../lib/i18n";

function formatProgress(ev: RepairProgress): string {
  return "Percentage" in ev
    ? `[${ev.Percentage.percent.toFixed(0)}%] ${ev.Percentage.message}`
    : ev.Activity.message;
}

interface UtilitiesProps {
  lang: Language;
  powerPlans: PowerPlanInfo[];
  onRunIntegrity: (tool: "sfc" | "dism" | "chkdsk") => Promise<RepairSummary>;
  onRunWindowsUpdate: () => Promise<string>;
  onRunNetworkRepair: () => Promise<string>;
  onRunShellRepair: () => Promise<string>;
  onSwitchPowerPlan: (guid: string) => Promise<void>;
}

export function Utilities({
  lang,
  powerPlans,
  onRunIntegrity,
  onRunWindowsUpdate,
  onRunNetworkRepair,
  onRunShellRepair,
  onSwitchPowerPlan,
}: UtilitiesProps) {
  const [running, setRunning] = useState<string | null>(null);
  const [logs, setLogs] = useState<string[]>([t(lang, "utilLogReady")]);
  const [summary, setSummary] = useState<RepairSummary | null>(null);

  const handleIntegrity = async (tool: "sfc" | "dism" | "chkdsk") => {
    setRunning(tool);
    setSummary(null);
    setLogs([t(lang, "utilLogRunningTool", { tool: tool.toUpperCase() })]);
    let unlisten: UnlistenFn | undefined;
    if (isTauriRuntime()) {
      try {
        unlisten = await listen<IntegrityProgressPayload>("integrity-progress", (event) => {
          const line = formatProgress(event.payload.progress);
          setLogs((prev) => [...prev.slice(-400), line]);
        });
      } catch {
        // Live events are best-effort; the final summary still contains all progress lines.
      }
    }
    try {
      const res = await onRunIntegrity(tool);
      setSummary(res);
      const lines = res.progress_events.map(formatProgress);
      setLogs(lines.length > 0 ? [...lines, res.summary] : [res.summary]);
    } catch (err) {
      setLogs([t(lang, "utilLogFailed", { error: String(err) })]);
    } finally {
      unlisten?.();
      setRunning(null);
    }
  };

  const handleAction = async (id: string, fn: () => Promise<string>) => {
    setRunning(id);
    setSummary(null);
    setLogs([t(lang, "utilLogRunningModule", { id })]);
    try {
      const msg = await fn();
      setLogs([msg]);
    } catch (err) {
      setLogs([t(lang, "utilLogFailed", { error: String(err) })]);
    } finally {
      setRunning(null);
    }
  };

  return (
    <div className="space-y-6">
      <header>
        <h1 className="text-2xl font-bold tracking-tight" style={{ color: "var(--text-primary)" }}>
          Utilities &amp; Windows Repair Center
        </h1>
        <p className="mt-1 text-sm" style={{ color: "var(--text-secondary)" }}>
          {t(lang, "utilSubtitle")}
        </p>
      </header>

      {/* Integrity Tools */}
      <section className="space-y-3">
        <h2 className="text-sm font-bold uppercase tracking-wider" style={{ color: "var(--text-muted)" }}>
          {t(lang, "utilSectionIntegrity")}
        </h2>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          {[
            {
              id: "sfc" as const,
              icon: Shield,
              title: "SFC /scannow",
              badge: t(lang, "utilBadgeUacRestore"),
              desc: t(lang, "utilSfcDesc"),
              btn: t(lang, "utilSfcBtn"),
            },
            {
              id: "dism" as const,
              icon: Wrench,
              title: "DISM /RestoreHealth",
              badge: t(lang, "utilBadgeUacRestore"),
              desc: t(lang, "utilDismDesc"),
              btn: t(lang, "utilDismBtn"),
            },
            {
              id: "chkdsk" as const,
              icon: CheckCircle2,
              title: t(lang, "utilChkdskTitle"),
              badge: t(lang, "utilBadgeReadOnly"),
              desc: t(lang, "utilChkdskDesc"),
              btn: t(lang, "utilChkdskBtn"),
            },
          ].map((tool) => (
            <div
              key={tool.id}
              className="flex flex-col justify-between rounded-2xl border p-5"
              style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
            >
              <div>
                <div className="flex items-center gap-2.5">
                  <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-orange-500/15 text-orange-400">
                    <tool.icon className="h-4 w-4" />
                  </div>
                  <h3 className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
                    {tool.title}
                  </h3>
                </div>
                <span className="mt-3 inline-block rounded-full bg-amber-500/15 px-2.5 py-0.5 text-[10px] font-bold text-amber-400">
                  {tool.badge}
                </span>
                <p className="mt-2 text-xs leading-relaxed" style={{ color: "var(--text-secondary)" }}>
                  {tool.desc}
                </p>
              </div>
              <button
                disabled={running !== null}
                onClick={() => handleIntegrity(tool.id)}
                className="mt-4 w-full rounded-xl py-2 text-xs font-semibold text-white cursor-pointer disabled:opacity-50"
                style={{ backgroundColor: "var(--accent)" }}
              >
                {running === tool.id ? t(lang, "utilRunning") : tool.btn}
              </button>
            </div>
          ))}
        </div>
      </section>

      {/* Extended Windows Repair */}
      <section className="space-y-3">
        <h2 className="text-sm font-bold uppercase tracking-wider" style={{ color: "var(--text-muted)" }}>
          {t(lang, "utilSectionRecovery")}
        </h2>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          {[
            {
              id: "wu",
              icon: RefreshCw,
              title: "Reset Windows Update",
              desc: t(lang, "utilWuDesc"),
              fn: () => handleAction("wu", onRunWindowsUpdate),
            },
            {
              id: "net",
              icon: Wifi,
              title: t(lang, "utilNetTitle"),
              desc: t(lang, "utilNetDesc"),
              fn: () => handleAction("net", onRunNetworkRepair),
            },
            {
              id: "shell",
              icon: FolderSync,
              title: t(lang, "utilShellTitle"),
              desc: t(lang, "utilShellDesc"),
              fn: () => handleAction("shell", onRunShellRepair),
            },
          ].map((item) => (
            <div
              key={item.id}
              className="flex flex-col justify-between rounded-2xl border p-5"
              style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
            >
              <div>
                <div className="flex items-center gap-2.5">
                  <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-sky-500/15 text-sky-400">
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
              <button
                disabled={running !== null}
                onClick={item.fn}
                className="mt-4 w-full rounded-xl border py-2 text-xs font-semibold cursor-pointer disabled:opacity-50"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-color)",
                  color: "var(--text-primary)",
                }}
              >
                {running === item.id ? t(lang, "utilRunning") : t(lang, "utilRunBtn")}
              </button>
            </div>
          ))}
        </div>
      </section>

      {/* Power Plan Manager (from Sparkle Utilities) */}
      {powerPlans.length > 0 && (
        <section className="space-y-3">
          <h2 className="text-sm font-bold uppercase tracking-wider" style={{ color: "var(--text-muted)" }}>
            {t(lang, "utilSectionPower")}
          </h2>
          <div className="flex flex-wrap gap-3">
            {powerPlans.map((plan) => (
              <button
                key={plan.guid}
                onClick={() => onSwitchPowerPlan(plan.guid)}
                className="inline-flex items-center gap-2 rounded-xl border px-4 py-2 text-xs font-semibold cursor-pointer"
                style={{
                  backgroundColor: plan.active ? "rgba(34, 197, 139, 0.14)" : "var(--bg-card)",
                  borderColor: plan.active ? "#22c58b" : "var(--border-color)",
                  color: plan.active ? "#22c58b" : "var(--text-primary)",
                }}
              >
                <Zap className="h-3.5 w-3.5" />
                {plan.name} {plan.active ? t(lang, "utilActiveSuffix") : ""}
              </button>
            ))}
          </div>
        </section>
      )}

      {/* Terminal Console */}
      <div
        className="rounded-2xl border p-4"
        style={{ backgroundColor: "var(--bg-console)", borderColor: "var(--border-color)" }}
      >
        <div className="flex items-center gap-2 pb-3 border-b border-white/10">
          <span className="h-2.5 w-2.5 rounded-full bg-red-500" />
          <span className="h-2.5 w-2.5 rounded-full bg-amber-400" />
          <span className="h-2.5 w-2.5 rounded-full bg-emerald-400" />
          <Terminal className="ml-2 h-3.5 w-3.5 text-slate-400" />
          <span className="text-[11px] font-bold tracking-wider text-slate-400">
            {t(lang, "utilConsoleHeader")}
          </span>
        </div>

        <div className="mt-3 max-h-48 overflow-auto space-y-1 font-mono text-xs text-slate-300">
          {logs.map((line, i) => (
            <div key={i}>{line}</div>
          ))}
        </div>

        {summary && (
          <div className="mt-3 border-t border-white/10 pt-3 text-xs space-y-1">
            <div className={summary.succeeded ? "font-bold text-emerald-400" : "font-bold text-red-400"}>
              {summary.summary} (exit code: {summary.exit_code})
            </div>
            {summary.next_steps.map((s, idx) => (
              <div key={idx} className="text-slate-300">
                • {s}
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
