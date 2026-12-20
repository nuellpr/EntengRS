import { useState, useMemo } from "react";
import { Search, PackageMinus, ShieldCheck, AlertTriangle, ShieldAlert } from "lucide-react";
import type { Language, StartupEntry, UwpAppInfo } from "../lib/tauri";
import { t } from "../lib/i18n";

// Mirrors the backend allow/block lists in src/lightener/appx.rs so the UI never offers
// a debloat button that the backend would reject.
const PROTECTED_PACKAGE_PREFIXES = [
  "Microsoft.WindowsStore",
  "Microsoft.StorePurchaseApp",
  "Microsoft.Services.Store.Engagement",
  "Microsoft.DesktopAppInstaller",
  "Microsoft.SecHealthUI",
  "Microsoft.Windows.ShellExperienceHost",
  "Microsoft.Windows.StartMenuExperienceHost",
  "Microsoft.UI.Xaml",
  "Microsoft.VCLibs",
  "Microsoft.NET.Native",
  "Microsoft.WindowsAppRuntime",
  "Microsoft.AAD.BrokerPlugin",
  "Microsoft.AccountsControl",
  "Microsoft.LockApp",
  "Microsoft.CredDialogHost",
  "Microsoft.ECApp",
  "Microsoft.Windows.SecureAssessmentBrowser",
  "Microsoft.Windows.ContentDeliveryManager",
  "Microsoft.AsyncTextService",
  "Microsoft.BioEnrollment",
  "Microsoft.Windows.OOBENetworkCaptivePortal",
  "Microsoft.Windows.OOBENetworkConnectionFlow",
  "Microsoft.Windows.ParentalControls",
  "Microsoft.XGpuEjectDialog",
  "Microsoft.Windows.CBSPreview",
  "Microsoft.Windows.Client.CBS",
  "Microsoft.Windows.CloudExperienceHost",
  "Microsoft.PPIProjection",
];

const SAFE_DEBLOAT_PREFIXES = [
  "Microsoft.BingNews",
  "Microsoft.BingWeather",
  "Microsoft.GetHelp",
  "Microsoft.Getstarted",
  "Microsoft.MicrosoftSolitaireCollection",
  "Microsoft.MixedReality.Portal",
  "Microsoft.People",
  "Microsoft.SkypeApp",
  "Microsoft.Xbox.TCUI",
  "Microsoft.XboxApp",
  "Microsoft.XboxGameOverlay",
  "Microsoft.XboxGamingOverlay",
  "Microsoft.XboxSpeechToTextOverlay",
  "Microsoft.ZuneMusic",
  "Microsoft.ZuneVideo",
  "Clipchamp.Clipchamp",
  "MicrosoftTeams",
  "Microsoft.WindowsFeedbackHub",
  "Microsoft.MicrosoftOfficeHub",
  "Microsoft.Microsoft3DViewer",
  "Microsoft.Print3D",
  "Microsoft.WindowsMaps",
];

type DebloatKind = "protected" | "safe" | "advanced";

function classifyDebloatPackage(name: string): DebloatKind {
  if (PROTECTED_PACKAGE_PREFIXES.some((prefix) => name.startsWith(prefix))) return "protected";
  if (SAFE_DEBLOAT_PREFIXES.some((prefix) => name.startsWith(prefix))) return "safe";
  return "advanced";
}

interface DebloatProps {
  lang: Language;
  apps: UwpAppInfo[];
  startups: StartupEntry[];
  onRefreshScan: () => void;
  onDebloatApp: (app: UwpAppInfo) => Promise<void>;
  onDisableStartup: (entry: StartupEntry) => Promise<void>;
}

export function Debloat({
  lang,
  apps,
  startups,
  onRefreshScan,
  onDebloatApp,
  onDisableStartup,
}: DebloatProps) {
  const [tab, setTab] = useState<"uwp" | "startup">("uwp");
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState<string | null>(null);

  const filteredApps = useMemo(() => {
    const q = query.trim().toLowerCase();
    return apps.filter(
      (a) => !q || a.name.toLowerCase().includes(q) || a.publisher.toLowerCase().includes(q),
    );
  }, [apps, query]);

  const filteredStartups = useMemo(() => {
    const q = query.trim().toLowerCase();
    return startups.filter(
      (s) => !q || s.name.toLowerCase().includes(q) || s.command.toLowerCase().includes(q),
    );
  }, [startups, query]);

  return (
    <div className="space-y-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold tracking-tight" style={{ color: "var(--text-primary)" }}>
            {t(lang, "debloatTitle")}
          </h1>
          <p className="mt-1 text-sm" style={{ color: "var(--text-secondary)" }}>
            {t(lang, "debloatSubtitle")}
          </p>
        </div>
        <button
          onClick={onRefreshScan}
          className="rounded-xl px-4 py-2 text-xs font-semibold text-white cursor-pointer"
          style={{ backgroundColor: "var(--accent)" }}
        >
          {t(lang, "debloatRescan")}
        </button>
      </header>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex gap-2">
          <button
            onClick={() => setTab("uwp")}
            className="rounded-xl border px-4 py-2 text-xs font-semibold cursor-pointer"
            style={{
              backgroundColor: tab === "uwp" ? "var(--accent)" : "var(--bg-card)",
              borderColor: tab === "uwp" ? "var(--accent)" : "var(--border-color)",
              color: tab === "uwp" ? "#fff" : "var(--text-secondary)",
            }}
          >
            {t(lang, "debloatTabUwp", { count: apps.length })}
          </button>
          <button
            onClick={() => setTab("startup")}
            className="rounded-xl border px-4 py-2 text-xs font-semibold cursor-pointer"
            style={{
              backgroundColor: tab === "startup" ? "var(--accent)" : "var(--bg-card)",
              borderColor: tab === "startup" ? "var(--accent)" : "var(--border-color)",
              color: tab === "startup" ? "#fff" : "var(--text-secondary)",
            }}
          >
            {t(lang, "debloatTabStartup", { count: startups.length })}
          </button>
        </div>

        <div className="relative w-full sm:w-64">
          <Search className="absolute left-3 top-2.5 h-4 w-4" style={{ color: "var(--text-muted)" }} />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t(lang, "debloatSearchPlaceholder")}
            className="w-full rounded-xl border py-2 pl-9 pr-3 text-xs outline-none"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: "var(--border-color)",
              color: "var(--text-primary)",
            }}
          />
        </div>
      </div>

      {apps.length === 0 && startups.length === 0 ? (
        <div
          className="rounded-2xl border p-6 text-sm"
          style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)", color: "var(--text-secondary)" }}
        >
          {t(lang, "debloatEmptyBefore")}
          <strong>{t(lang, "debloatRescan")}</strong>
          {t(lang, "debloatEmptyAfter")}
        </div>
      ) : tab === "uwp" ? (
        <div
          className="overflow-hidden rounded-2xl border"
          style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
        >
          <div className="max-h-[460px] overflow-auto">
            <table className="w-full text-left text-xs">
              <thead
                className="sticky top-0 border-b text-[11px] uppercase"
                style={{ backgroundColor: "var(--bg-elevated)", borderColor: "var(--border-color)", color: "var(--text-muted)" }}
              >
                <tr>
                  <th className="px-4 py-3">{t(lang, "debloatColName")}</th>
                  <th className="px-4 py-3">Publisher</th>
                  <th className="px-4 py-3 text-right">{t(lang, "debloatColAction")}</th>
                </tr>
              </thead>
              <tbody className="divide-y" style={{ borderColor: "var(--border-color)" }}>
                {filteredApps.slice(0, 80).map((app) => {
                  const kind = classifyDebloatPackage(app.name);
                  return (
                    <tr key={app.package_full_name} className="hover:bg-white/[0.02]">
                      <td className="px-4 py-3 font-medium" style={{ color: "var(--text-primary)" }}>
                        <div>{app.name}</div>
                        <div className="text-[10px] font-mono" style={{ color: "var(--text-muted)" }}>
                          {app.package_full_name}
                        </div>
                      </td>
                      <td className="px-4 py-3 truncate max-w-[200px]" style={{ color: "var(--text-secondary)" }}>
                        {app.publisher}
                      </td>
                      <td className="px-4 py-3 text-right">
                        <button
                          disabled={busy === app.package_full_name || kind !== "safe"}
                          title={kind === "safe" ? undefined : t(lang, kind === "protected" ? "debloatProtected" : "debloatNotSafe")}
                          onClick={async () => {
                            setBusy(app.package_full_name);
                            try {
                              await onDebloatApp(app);
                            } finally {
                              setBusy(null);
                            }
                          }}
                          className={
                            kind === "protected"
                              ? "inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-[11px] font-semibold text-slate-400 border-slate-500/30 bg-slate-500/10 cursor-not-allowed opacity-70"
                              : "inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-[11px] font-semibold text-amber-400 border-amber-500/30 bg-amber-500/10 cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
                          }
                        >
                          {kind === "protected" ? (
                            <ShieldAlert className="h-3.5 w-3.5" />
                          ) : (
                            <PackageMinus className="h-3.5 w-3.5" />
                          )}
                          {kind === "protected"
                            ? t(lang, "debloatProtected")
                            : kind === "advanced"
                              ? t(lang, "debloatNotSafe")
                              : t(lang, "debloatSafeDebloat")}
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          <div className="flex items-center gap-2 border-t px-4 py-2.5 text-[11px] text-emerald-400" style={{ borderColor: "var(--border-color)" }}>
            <ShieldCheck className="h-3.5 w-3.5" />
            {t(lang, "debloatFooterNote")}
          </div>
        </div>
      ) : (
        <div className="space-y-2.5">
          {filteredStartups.map((entry) => (
            <div
              key={entry.name + entry.location}
              className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border p-4"
              style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
            >
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2">
                  <span className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
                    {entry.name}
                  </span>
                  <span className="rounded-full bg-sky-500/15 px-2 py-0.5 text-[10px] font-semibold text-sky-400">
                    {entry.source}
                  </span>
                </div>
                <div className="mt-1 truncate text-xs font-mono" style={{ color: "var(--text-muted)" }}>
                  {entry.command}
                </div>
              </div>
              <button
                disabled={busy === entry.name}
                onClick={async () => {
                  setBusy(entry.name);
                  try {
                    await onDisableStartup(entry);
                  } finally {
                    setBusy(null);
                  }
                }}
                className="inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-semibold cursor-pointer"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-color)",
                  color: "var(--text-primary)",
                }}
              >
                <AlertTriangle className="h-3.5 w-3.5 text-amber-400" />
                {t(lang, "debloatDisableBackup")}
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
