import { useState } from "react";
import { Trash2, ShieldCheck, RefreshCw } from "lucide-react";
import { CleanerIcon, IconTile } from "../components/ColoredIcons";
import type { CleanerCategoryScan, Language } from "../lib/tauri";
import { formatBytes } from "../lib/tauri";
import { localizeCleanerCategory, t } from "../lib/i18n";

interface CleanerProps {
  lang: Language;
  categories: CleanerCategoryScan[];
  scanning: boolean;
  scanProgress: number;
  onScanCleaner: () => Promise<void>;
  onCleanCategory: (cat: CleanerCategoryScan) => Promise<void>;
}

export function Cleaner({
  lang,
  categories,
  scanning,
  scanProgress,
  onScanCleaner,
  onCleanCategory,
}: CleanerProps) {
  const [busyId, setBusyId] = useState<string | null>(null);
  const [cleanProgress, setCleanProgress] = useState(0);
  const totalBytes = categories.reduce((acc, c) => acc + c.total_bytes, 0);

  return (
    <div className="space-y-6 animate-page-in">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <IconTile tone="sky" className="h-11 w-11">
            <CleanerIcon className="h-6 w-6" />
          </IconTile>
          <div>
            <h1 className="text-2xl font-bold tracking-tight" style={{ color: "var(--text-primary)" }}>
              System Cleaner (Recycle Bin)
            </h1>
            <p className="mt-0.5 text-sm" style={{ color: "var(--text-secondary)" }}>
              {t(lang, "cleanerSubtitle")}
            </p>
          </div>
        </div>
        <button
          onClick={onScanCleaner}
          disabled={scanning}
          className="inline-flex items-center gap-2 rounded-xl px-4 py-2.5 text-xs font-semibold text-white cursor-pointer disabled:opacity-50"
          style={{ backgroundColor: "var(--accent)" }}
        >
          <RefreshCw className={`h-3.5 w-3.5 ${scanning ? "animate-spin" : ""}`} />
          {scanning ? t(lang, "cleanerScanningPct", { pct: scanProgress }) : t(lang, "cleanerScanBtn")}
        </button>
      </header>

      {scanning && (
        <div
          className="rounded-2xl border p-5 space-y-2.5"
          style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
        >
          <div className="flex items-center justify-between text-xs font-semibold">
            <span style={{ color: "var(--text-secondary)" }}>
              {scanProgress < 35
                ? t(lang, "cleanerStage1")
                : scanProgress < 70
                  ? t(lang, "cleanerStage2")
                  : scanProgress < 95
                    ? t(lang, "cleanerStage3")
                    : t(lang, "cleanerStage4")}
            </span>
            <span className="font-mono text-orange-400">{scanProgress}%</span>
          </div>
          <div className="h-2.5 w-full overflow-hidden rounded-full bg-slate-800/80">
            <div
              className="h-full rounded-full animate-shimmer transition-all duration-150"
              style={{
                width: `${Math.max(1, Math.min(100, scanProgress))}%`,
                backgroundImage: "linear-gradient(90deg, #f26e22, #f59e0b, #22c58b, #f26e22)",
              }}
            />
          </div>
        </div>
      )}

      {busyId && (
        <div
          className="rounded-2xl border p-4 space-y-2 animate-page-in"
          style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
        >
          <div className="flex items-center justify-between text-xs font-semibold">
            <span style={{ color: "var(--text-secondary)" }}>
              {t(lang, "cleanerMovingFiles")}
            </span>
            <span className="font-mono text-emerald-400">{cleanProgress}%</span>
          </div>
          <div className="h-2.5 w-full overflow-hidden rounded-full bg-slate-800/80">
            <div
              className="h-full rounded-full animate-shimmer transition-all duration-150"
              style={{
                width: `${cleanProgress}%`,
                backgroundImage: "linear-gradient(90deg, #38bdf8, #22c58b, #38bdf8)",
              }}
            />
          </div>
        </div>
      )}

      {categories.length > 0 && (
        <div
          className="flex flex-wrap items-center justify-between gap-4 rounded-2xl border p-5"
          style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
        >
          <div className="flex items-center gap-3">
            <IconTile tone="orange" className="h-10 w-10">
              <CleanerIcon className="h-5 w-5" />
            </IconTile>
            <div>
              <div className="text-xs font-semibold uppercase" style={{ color: "var(--text-muted)" }}>
                {t(lang, "cleanerPotential")}
              </div>
              <div className="text-2xl font-bold" style={{ color: "var(--text-primary)" }}>
                {formatBytes(totalBytes)}
              </div>
            </div>
          </div>
          <span className="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/15 px-3 py-1 text-xs font-semibold text-emerald-400">
            <ShieldCheck className="h-3.5 w-3.5" />
            {t(lang, "cleanerReversibleBadge")}
          </span>
        </div>
      )}

      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {categories.map((cat) => {
          const localized = localizeCleanerCategory(lang, cat.id, cat.name, cat.description);
          return (
            <div
              key={cat.id}
              className="card-interactive flex flex-col justify-between rounded-2xl border p-5"
              style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
            >
              <div>
                <div className="flex items-start justify-between gap-2">
                  <h3 className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
                    {localized.name}
                  </h3>
                  <span className="rounded-full bg-sky-500/15 px-2.5 py-0.5 text-xs font-bold text-sky-400">
                    {formatBytes(cat.total_bytes)}
                  </span>
                </div>
                <p className="mt-2 text-xs leading-relaxed" style={{ color: "var(--text-secondary)" }}>
                  {localized.description}
                </p>
                <div className="mt-3 text-[11px] font-mono" style={{ color: "var(--text-muted)" }}>
                  {t(lang, "cleanerFilesDetected", { count: cat.file_count })}
                </div>
              </div>

              <button
                disabled={cat.file_count === 0 || busyId === cat.id || cat.id === "recycle_bin"}
                onClick={async () => {
                  setBusyId(cat.id);
                  setCleanProgress(8);
                  const timer = window.setInterval(() => {
                    setCleanProgress((p) => (p < 92 ? Math.min(92, p + 9) : p));
                  }, 90);
                  try {
                    await onCleanCategory(cat);
                    window.clearInterval(timer);
                    setCleanProgress(100);
                    await new Promise((r) => setTimeout(r, 300));
                  } finally {
                    window.clearInterval(timer);
                    setBusyId(null);
                    setCleanProgress(0);
                  }
                }}
                className="mt-4 inline-flex w-full items-center justify-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-semibold cursor-pointer disabled:opacity-40"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-color)",
                  color: "var(--text-primary)",
                }}
              >
                <Trash2 className="h-3.5 w-3.5 text-orange-400" />
                {cat.id === "recycle_bin"
                  ? t(lang, "cleanerAlreadyInBin")
                  : busyId === cat.id
                    ? t(lang, "cleanerMoving")
                    : t(lang, "cleanerMoveToBin")}
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}
