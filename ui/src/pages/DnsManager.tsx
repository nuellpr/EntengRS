import { useState } from "react";
import { Zap, Trash2, Check, RotateCcw } from "lucide-react";
import { DnsIcon, IconTile } from "../components/ColoredIcons";
import { DnsProviderLogo } from "../components/DnsProviderLogo";
import type { DnsPingResult, DnsProvider, Language } from "../lib/tauri";
import { localizeDnsDescription, t } from "../lib/i18n";

interface DnsManagerProps {
  lang: Language;
  presets: DnsProvider[];
  currentDns: string[];
  onPingAll: () => Promise<DnsPingResult[]>;
  onApplyDns: (primary: string, secondary?: string) => Promise<void>;
  onResetDhcp: () => Promise<void>;
  onFlushDns: () => Promise<void>;
}

export function DnsManager({
  lang,
  presets,
  currentDns,
  onPingAll,
  onApplyDns,
  onResetDhcp,
  onFlushDns,
}: DnsManagerProps) {
  const [pings, setPings] = useState<DnsPingResult[]>([]);
  const [pinging, setPinging] = useState(false);
  const [customPrimary, setCustomPrimary] = useState("");
  const [customSecondary, setCustomSecondary] = useState("");
  const [busy, setBusy] = useState<string | null>(null);

  const handlePing = async () => {
    setPinging(true);
    try {
      const res = await onPingAll();
      setPings(res);
    } finally {
      setPinging(false);
    }
  };

  return (
    <div className="space-y-6 animate-page-in">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <IconTile tone="sky" className="h-11 w-11">
            <DnsIcon className="h-6 w-6" />
          </IconTile>
          <div>
            <h1 className="text-2xl font-bold tracking-tight" style={{ color: "var(--text-primary)" }}>
              DNS Manager
            </h1>
            <p className="mt-0.5 text-sm" style={{ color: "var(--text-secondary)" }}>
              {t(lang, "dnsSubtitle")}
            </p>
          </div>
        </div>

        <div className="flex flex-wrap gap-2">
          <button
            onClick={onResetDhcp}
            className="inline-flex items-center gap-1.5 rounded-xl border px-3.5 py-2 text-xs font-semibold cursor-pointer transition hover:opacity-90"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: "var(--border-color)",
              color: "var(--text-primary)",
            }}
          >
            <RotateCcw className="h-3.5 w-3.5 text-amber-400" />
            Reset DHCP
          </button>
          <button
            onClick={onFlushDns}
            className="inline-flex items-center gap-1.5 rounded-xl border px-3.5 py-2 text-xs font-semibold cursor-pointer transition hover:opacity-90"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: "var(--border-color)",
              color: "var(--text-primary)",
            }}
          >
            <Trash2 className="h-3.5 w-3.5 text-rose-400" />
            Flush DNS
          </button>
          <button
            onClick={handlePing}
            disabled={pinging}
            className="inline-flex items-center gap-1.5 rounded-xl px-4 py-2 text-xs font-semibold text-white cursor-pointer disabled:opacity-50"
            style={{ backgroundColor: "var(--accent)" }}
          >
            <Zap className={`h-3.5 w-3.5 ${pinging ? "animate-pulse" : ""}`} />
            {pinging ? t(lang, "dnsMeasuring") : t(lang, "dnsFindFastest")}
          </button>
        </div>
      </header>

      {/* Current DNS Bar */}
      <div
        className="flex flex-wrap items-center gap-3 rounded-2xl border p-4 text-xs"
        style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
      >
        <DnsIcon className="h-4.5 w-4.5" />
        <span className="font-semibold" style={{ color: "var(--text-secondary)" }}>
          {t(lang, "dnsCurrentLabel")}
        </span>
        {currentDns.length > 0 ? (
          currentDns.map((ip) => (
            <span key={ip} className="rounded-lg bg-sky-500/15 px-2.5 py-1 font-mono font-bold text-sky-400">
              {ip}
            </span>
          ))
        ) : (
          <span style={{ color: "var(--text-muted)" }}>{t(lang, "dnsAutoDhcp")}</span>
        )}
      </div>

      {/* Fastest Ping Results */}
      {pings.length > 0 && (
        <div
          className="rounded-2xl border p-5 space-y-3"
          style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
        >
          <h2 className="text-sm font-bold" style={{ color: "var(--text-primary)" }}>
            {t(lang, "dnsBenchTitle")}
          </h2>
          <div className="space-y-2">
            {pings.map((p, idx) => (
              <div key={p.id} className="flex items-center justify-between gap-4 text-xs">
                <div className="flex items-center gap-2 w-52">
                  <span className="font-mono text-[11px]" style={{ color: "var(--text-muted)" }}>
                    #{idx + 1}
                  </span>
                  <DnsProviderLogo id={p.id} name={p.name} size="sm" />
                  <span className="font-semibold truncate" style={{ color: "var(--text-primary)" }}>
                    {p.name}
                  </span>
                </div>
                <div className="flex-1 h-2 rounded-full bg-slate-700/30 overflow-hidden">
                  <div
                    className="h-full rounded-full"
                    style={{
                      width: p.latency_ms ? `${Math.max(12, Math.min(100, 100 - p.latency_ms / 3))}%` : "4%",
                      backgroundColor: idx === 0 && p.reachable ? "#22c58b" : "#38bdf8",
                    }}
                  />
                </div>
                <span
                  className="w-20 text-right font-mono font-bold"
                  style={{ color: p.reachable ? "#22c58b" : "#ef4444" }}
                >
                  {p.latency_ms !== null ? `${p.latency_ms} ms` : "Timeout"}
                </span>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Preset Providers */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {presets.map((dns) => {
          const isActive = currentDns[0] === dns.primary;
          return (
          <div
            key={dns.id}
            className="card-interactive flex flex-col justify-between rounded-2xl border p-5"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: isActive ? "#22c58b" : "var(--border-color)",
            }}
          >
            <div>
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2.5">
                  <DnsProviderLogo id={dns.id} name={dns.name} active={isActive} />
                  <h3 className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
                    {dns.name}
                  </h3>
                </div>
                {isActive ? (
                  <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/20 px-2.5 py-0.5 text-[10px] font-bold text-emerald-400">
                    <span className="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse" />
                    {t(lang, "dnsActive")}
                  </span>
                ) : dns.recommended ? (
                  <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] font-bold text-emerald-400">
                    {t(lang, "dnsRecommended")}
                  </span>
                ) : null}
              </div>
              <div className="mt-2 font-mono text-xs" style={{ color: "var(--text-muted)" }}>
                {dns.primary} • {dns.secondary}
              </div>
              <p className="mt-2 text-xs" style={{ color: "var(--text-secondary)" }}>
                {localizeDnsDescription(lang, dns.id, dns.description)}
              </p>
            </div>

            <button
              disabled={busy === dns.id}
              onClick={async () => {
                setBusy(dns.id);
                try {
                  await onApplyDns(dns.primary, dns.secondary);
                } finally {
                  setBusy(null);
                }
              }}
              className="mt-4 inline-flex w-full items-center justify-center gap-1.5 rounded-xl border py-2 text-xs font-semibold cursor-pointer"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-color)",
                color: "var(--text-primary)",
              }}
            >
              <Check className="h-3.5 w-3.5 text-emerald-400" />
              {busy === dns.id
                ? t(lang, "applying")
                : isActive
                  ? t(lang, "dnsInUse")
                  : t(lang, "dnsUseThis")}
            </button>
          </div>
          );
        })}

        {/* Custom DNS */}
        <div
          className="flex flex-col justify-between rounded-2xl border p-5"
          style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
        >
          <div className="space-y-2.5">
            <h3 className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
              {t(lang, "dnsCustomTitle")}
            </h3>
            <input
              value={customPrimary}
              onChange={(e) => setCustomPrimary(e.target.value)}
              placeholder={t(lang, "dnsCustomPrimaryPh")}
              className="w-full rounded-lg border px-3 py-1.5 text-xs font-mono outline-none"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-color)",
                color: "var(--text-primary)",
              }}
            />
            <input
              value={customSecondary}
              onChange={(e) => setCustomSecondary(e.target.value)}
              placeholder={t(lang, "dnsCustomSecondaryPh")}
              className="w-full rounded-lg border px-3 py-1.5 text-xs font-mono outline-none"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-color)",
                color: "var(--text-primary)",
              }}
            />
          </div>
          <button
            disabled={!customPrimary.trim()}
            onClick={() => onApplyDns(customPrimary.trim(), customSecondary.trim() || undefined)}
            className="mt-4 w-full rounded-xl py-2 text-xs font-semibold text-white cursor-pointer disabled:opacity-40"
            style={{ backgroundColor: "var(--accent)" }}
          >
            {t(lang, "dnsApplyCustom")}
          </button>
        </div>
      </div>
    </div>
  );
}
