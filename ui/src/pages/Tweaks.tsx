import { useState, useMemo } from "react";
import { AlertTriangle, Play, RefreshCw, Search, ShieldCheck } from "lucide-react";
import {
  IconTile,
  PresetBalanceIcon,
  PresetRocketIcon,
  PresetShieldIcon,
  TweaksIcon,
} from "../components/ColoredIcons";
import type { Language, TweakCatalogItem } from "../lib/tauri";
import { t } from "../lib/i18n";

interface TweaksProps {
  lang: Language;
  tweaks: TweakCatalogItem[];
  osBuild: number;
  onApplyTweak: (tweak: TweakCatalogItem) => Promise<void>;
  onApplyPreset: (preset: "Safe" | "Balanced" | "Max") => Promise<void>;
  onRestartExplorer: () => Promise<void>;
  onPreviewTweak: (tweak: TweakCatalogItem) => void;
}

const CATEGORIES = [
  "All",
  "Performance",
  "Privacy",
  "Gaming",
  "Appearance",
  "Network",
  "Services",
  "General",
] as const;

export function Tweaks({
  lang,
  tweaks,
  osBuild,
  onApplyTweak,
  onApplyPreset,
  onRestartExplorer,
  onPreviewTweak,
}: TweaksProps) {
  const isWin11 = osBuild >= 22000;
  // `null` means "auto": follow the detected OS until the user picks a tab explicitly,
  // because `osBuild` starts as a Windows 10 fallback until get_app_info resolves.
  const [osFilterChoice, setOsFilterChoice] = useState<"win10" | "win11_only" | "all" | null>(null);
  const osFilter = osFilterChoice ?? (isWin11 ? "all" : "win10");
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState<(typeof CATEGORIES)[number]>("All");
  const [preset, setPreset] = useState<"Safe" | "Balanced" | "Max">("Safe");
  const [busyId, setBusyId] = useState<string | null>(null);
  const [restartingExp, setRestartingExp] = useState(false);
  const [applyingPreset, setApplyingPreset] = useState(false);
  const [presetProgress, setPresetProgress] = useState(0);

  const win10Count = useMemo(
    () => tweaks.filter((tw) => (tw.min_windows_build ?? 18362) < 22000).length,
    [tweaks],
  );
  const win11OnlyCount = useMemo(
    () => tweaks.filter((tw) => (tw.min_windows_build ?? 18362) >= 22000).length,
    [tweaks],
  );

  const countForPreset = (p: "Safe" | "Balanced" | "Max") => {
    const supportedTweaks = tweaks.filter((tw) => tw.supported !== false);
    if (p === "Safe") return supportedTweaks.filter((tw) => tw.risk === "Safe").length;
    if (p === "Balanced")
      return supportedTweaks.filter((tw) => tw.risk === "Safe" || tw.risk === "Balanced").length;
    return supportedTweaks.length;
  };

  const handleRunPreset = async (p: "Safe" | "Balanced" | "Max") => {
    setApplyingPreset(true);
    setPresetProgress(1);
    const timer = window.setInterval(() => {
      setPresetProgress((prev) => (prev < 92 ? Math.min(92, prev + 8) : prev));
    }, 85);
    try {
      await onApplyPreset(p);
      window.clearInterval(timer);
      setPresetProgress(100);
      await new Promise((r) => setTimeout(r, 350));
    } finally {
      window.clearInterval(timer);
      setApplyingPreset(false);
    }
  };

  const filtered = useMemo(() => {
    return tweaks.filter((tw) => {
      const minBuild = tw.min_windows_build ?? 18362;
      const osOk =
        osFilter === "all"
          ? true
          : osFilter === "win10"
            ? minBuild < 22000
            : minBuild >= 22000;
      const catOk = category === "All" || tw.category === category;
      const q = search.trim().toLowerCase();
      const textOk =
        !q || tw.title.toLowerCase().includes(q) || tw.description.toLowerCase().includes(q);
      return osOk && catOk && textOk;
    });
  }, [tweaks, osFilter, category, search]);

  return (
    <div className="space-y-6 animate-page-in">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <IconTile tone="orange" className="h-11 w-11">
            <TweaksIcon className="h-6 w-6" />
          </IconTile>
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="text-2xl font-bold tracking-tight" style={{ color: "var(--text-primary)" }}>
                {t(lang, "tweaksTitle")}
              </h1>
              <span
                className="rounded-full px-2.5 py-0.5 text-[11px] font-bold"
                style={{
                  backgroundColor: isWin11 ? "rgba(168, 85, 247, 0.16)" : "rgba(56, 189, 248, 0.16)",
                  color: isWin11 ? "#c084fc" : "#38bdf8",
                }}
              >
                {isWin11 ? `Windows 11 (Build ${osBuild})` : `Windows 10 (Build ${osBuild})`}
              </span>
            </div>
            <p className="mt-0.5 text-sm" style={{ color: "var(--text-secondary)" }}>
              {t(lang, "tweaksSubtitle", { count: tweaks.length })}
            </p>
          </div>
        </div>
        <button
          disabled={restartingExp}
          onClick={async () => {
            setRestartingExp(true);
            try {
              await onRestartExplorer();
            } finally {
              setRestartingExp(false);
            }
          }}
          className="inline-flex items-center gap-1.5 rounded-xl border px-3.5 py-2 text-xs font-semibold cursor-pointer disabled:opacity-50"
          style={{
            backgroundColor: "var(--bg-card)",
            borderColor: "var(--border-color)",
            color: "var(--text-primary)",
          }}
        >
          <RefreshCw className={`h-3.5 w-3.5 text-sky-400 ${restartingExp ? "animate-spin" : ""}`} />
          {restartingExp ? t(lang, "tweaksRestarting") : t(lang, "tweaksRestartExplorer")}
        </button>
      </header>

      {/* Preset Selector */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        {[
          {
            id: "Safe" as const,
            title: t(lang, "tweaksPresetSafeTitle"),
            desc: t(lang, "tweaksPresetSafeDesc"),
            color: "#22c58b",
            tone: "emerald" as const,
            Icon: PresetShieldIcon,
          },
          {
            id: "Balanced" as const,
            title: t(lang, "tweaksPresetBalancedTitle"),
            desc: t(lang, "tweaksPresetBalancedDesc"),
            color: "#38bdf8",
            tone: "sky" as const,
            Icon: PresetBalanceIcon,
          },
          {
            id: "Max" as const,
            title: t(lang, "tweaksPresetMaxTitle"),
            desc: t(lang, "tweaksPresetMaxDesc"),
            color: "#f59e0b",
            tone: "amber" as const,
            Icon: PresetRocketIcon,
          },
        ].map((p) => {
          const active = preset === p.id;
          const totalInPreset = countForPreset(p.id);
          return (
            <div
              key={p.id}
              onClick={() => setPreset(p.id)}
              className="card-interactive rounded-2xl border p-4 text-left cursor-pointer"
              style={{
                backgroundColor: active ? "var(--bg-elevated)" : "var(--bg-card)",
                borderColor: active ? p.color : "var(--border-color)",
              }}
            >
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2.5 min-w-0">
                  <IconTile tone={p.tone} className="h-9 w-9">
                    <p.Icon className="h-5 w-5" />
                  </IconTile>
                  <div className="min-w-0">
                    <div className="font-semibold text-sm truncate" style={{ color: "var(--text-primary)" }}>
                      {p.title}
                    </div>
                    <div className="text-[11px] font-mono" style={{ color: "var(--text-muted)" }}>
                      {totalInPreset} Tweak
                    </div>
                  </div>
                </div>

                {active && (
                  <button
                    type="button"
                    disabled={applyingPreset}
                    onClick={(e) => {
                      e.stopPropagation();
                      handleRunPreset(p.id);
                    }}
                    className="inline-flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-xs font-semibold text-white shadow-sm transition hover:opacity-95 disabled:opacity-60 cursor-pointer shrink-0"
                    style={{ backgroundColor: p.color }}
                  >
                    <Play className="h-3 w-3 fill-current" />
                    {applyingPreset ? `${presetProgress}%` : t(lang, "tweaksApplyAll")}
                  </button>
                )}
              </div>
              <p className="mt-2.5 text-xs leading-relaxed" style={{ color: "var(--text-secondary)" }}>
                {p.desc}
              </p>
            </div>
          );
        })}
      </div>

      {applyingPreset && (
        <div
          className="rounded-2xl border p-4 space-y-2 animate-page-in"
          style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
        >
          <div className="flex items-center justify-between text-xs font-semibold">
            <span style={{ color: "var(--text-secondary)" }}>
              {t(lang, "tweaksApplyingPreset", { preset, count: countForPreset(preset) })}
            </span>
            <span className="font-mono text-emerald-400">{presetProgress}%</span>
          </div>
          <div className="h-2.5 w-full overflow-hidden rounded-full bg-slate-800/80">
            <div
              className="h-full rounded-full animate-shimmer transition-all duration-150"
              style={{
                width: `${presetProgress}%`,
                backgroundImage: "linear-gradient(90deg, #22c58b, #38bdf8, #f26e22, #22c58b)",
              }}
            />
          </div>
        </div>
      )}

      {/* OS Separation Tabs (Windows 10 vs Windows 11) */}
      <div className="flex flex-wrap items-center gap-2">
        {[
          { id: "win10" as const, label: `Windows 10 (${win10Count})`, color: "#38bdf8" },
          {
            id: "win11_only" as const,
            label: t(lang, "tweaksWin11Only", { count: win11OnlyCount }),
            color: "#a855f7",
          },
          {
            id: "all" as const,
            label: t(lang, "tweaksAllOs", { count: tweaks.length }),
            color: "var(--accent)",
          },
        ].map((tab) => {
          const active = osFilter === tab.id;
          return (
            <button
              key={tab.id}
              onClick={() => setOsFilterChoice(tab.id)}
              className="rounded-xl border px-3.5 py-2 text-xs font-semibold cursor-pointer transition"
              style={{
                backgroundColor: active ? `${tab.color}22` : "var(--bg-card)",
                borderColor: active ? tab.color : "var(--border-color)",
                color: active ? tab.color : "var(--text-secondary)",
              }}
            >
              {tab.label}
            </button>
          );
        })}
      </div>

      {/* Filter & Search Bar */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-3">
        <div className="flex flex-wrap gap-1.5">
          {CATEGORIES.map((cat) => (
            <button
              key={cat}
              onClick={() => setCategory(cat)}
              className="rounded-lg border px-3 py-1.5 text-xs font-medium cursor-pointer transition"
              style={{
                backgroundColor: category === cat ? "var(--accent)" : "var(--bg-card)",
                borderColor: category === cat ? "var(--accent)" : "var(--border-color)",
                color: category === cat ? "#ffffff" : "var(--text-secondary)",
              }}
            >
              {cat === "All" ? t(lang, "tweaksCategoryAll") : cat}
            </button>
          ))}
        </div>

        <div className="relative w-full md:w-64">
          <Search className="absolute left-3 top-2.5 h-4 w-4" style={{ color: "var(--text-muted)" }} />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t(lang, "tweaksSearchPlaceholder")}
            className="w-full rounded-xl border py-2 pl-9 pr-3 text-xs outline-none"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: "var(--border-color)",
              color: "var(--text-primary)",
            }}
          />
        </div>
      </div>

      {/* Tweaks Grid */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {filtered.map((tweak) => {
          const riskColor =
            tweak.risk === "Safe" ? "#22c58b" : tweak.risk === "Balanced" ? "#38bdf8" : "#f59e0b";
          return (
            <div
              key={tweak.id}
              className="card-interactive flex flex-col justify-between rounded-2xl border p-5"
              style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
            >
              <div>
                <div className="flex items-start justify-between gap-2">
                  <div className="flex items-center gap-2.5">
                    <IconTile tone={tweak.risk === "Safe" ? "emerald" : tweak.risk === "Balanced" ? "sky" : "amber"} className="h-8 w-8">
                      <TweaksIcon className="h-4 w-4" />
                    </IconTile>
                    <h3 className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
                      {tweak.title}
                    </h3>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    {(tweak.min_windows_build ?? 18362) >= 22000 ? (
                      <span className="rounded-full bg-violet-500/15 px-2 py-0.5 text-[10px] font-bold text-violet-400">
                        {t(lang, "tweaksBadgeWin11")}
                      </span>
                    ) : (
                      <span className="rounded-full bg-sky-500/15 px-2 py-0.5 text-[10px] font-bold text-sky-400">
                        {t(lang, "tweaksBadgeWin10And11")}
                      </span>
                    )}
                    {tweak.requires_admin && (
                      <span className="rounded-full bg-amber-500/15 px-2 py-0.5 text-[10px] font-bold text-amber-400">
                        Admin
                      </span>
                    )}
                    <span
                      className="rounded-full px-2 py-0.5 text-[10px] font-bold"
                      style={{ backgroundColor: `${riskColor}22`, color: riskColor }}
                    >
                      {tweak.risk}
                    </span>
                  </div>
                </div>
                <p className="mt-2 text-xs leading-relaxed" style={{ color: "var(--text-secondary)" }}>
                  {tweak.description}
                </p>
                <div className="mt-2 flex items-center gap-1.5 text-[11px] text-emerald-400">
                  <ShieldCheck className="h-3.5 w-3.5 shrink-0" />
                  <span>{tweak.rollback_note}</span>
                </div>
                {tweak.supported === false && tweak.unsupported_reason && (
                  <div className="mt-2 flex items-center gap-1.5 rounded-lg bg-amber-500/10 border border-amber-500/25 px-2.5 py-1.5 text-[11px] text-amber-400">
                    <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                    <span>{tweak.unsupported_reason}</span>
                  </div>
                )}
              </div>

              <div className="mt-4 flex items-center justify-between pt-3 border-t" style={{ borderColor: "var(--border-color)" }}>
                <span className="text-[11px] font-mono" style={{ color: "var(--text-muted)" }}>
                  {tweak.category}
                </span>
                <div className="flex gap-2">
                  <button
                    onClick={() => onPreviewTweak(tweak)}
                    className="rounded-lg border px-3 py-1.5 text-xs font-semibold cursor-pointer"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-color)",
                      color: "var(--text-primary)",
                    }}
                  >
                    {t(lang, "preview")}
                  </button>
                  <button
                    disabled={busyId === tweak.id || tweak.supported === false}
                    onClick={async () => {
                      setBusyId(tweak.id);
                      try {
                        await onApplyTweak(tweak);
                      } finally {
                        setBusyId(null);
                      }
                    }}
                    className="rounded-lg px-3 py-1.5 text-xs font-semibold text-white cursor-pointer disabled:opacity-40"
                    style={{ backgroundColor: "var(--accent)" }}
                  >
                    {tweak.supported === false
                      ? t(lang, "tweaksUnsupported")
                      : busyId === tweak.id
                        ? t(lang, "applying")
                        : t(lang, "apply")}
                  </button>
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
