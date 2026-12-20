import {
  ShieldCheck,
  ShieldAlert,
  Sun,
  Moon,
} from "lucide-react";
import {
  DashboardIcon,
  TweaksIcon,
  DebloatIcon,
  CleanerIcon,
  UtilitiesIcon,
  DnsIcon,
  RestoreIcon,
  SettingsIcon,
} from "./ColoredIcons";
import logoUrl from "../assets/logo.png";
import type { Language, ThemeMode } from "../lib/tauri";
import { t } from "../lib/i18n";

export type NavTab =
  | "dashboard"
  | "tweaks"
  | "debloat"
  | "cleaner"
  | "utilities"
  | "dns"
  | "restore"
  | "settings";

interface SidebarProps {
  active: NavTab;
  onSelect: (tab: NavTab) => void;
  lang: Language;
  theme: ThemeMode;
  elevated: boolean;
  arch: string;
  onToggleTheme: () => void;
  onToggleLang: () => void;
  onRelaunchAdmin: () => void;
}

export function Sidebar({
  active,
  onSelect,
  lang,
  theme,
  elevated,
  arch,
  onToggleTheme,
  onToggleLang,
  onRelaunchAdmin,
}: SidebarProps) {
  const navItems: Array<{ id: NavTab; label: string; icon: typeof DashboardIcon }> = [
    { id: "dashboard", label: t(lang, "dashboard"), icon: DashboardIcon },
    { id: "tweaks", label: t(lang, "tweaks"), icon: TweaksIcon },
    { id: "debloat", label: t(lang, "debloat"), icon: DebloatIcon },
    { id: "cleaner", label: t(lang, "cleaner"), icon: CleanerIcon },
    { id: "utilities", label: t(lang, "utilities"), icon: UtilitiesIcon },
    { id: "dns", label: t(lang, "dns"), icon: DnsIcon },
    { id: "restore", label: t(lang, "restore"), icon: RestoreIcon },
    { id: "settings", label: t(lang, "settings"), icon: SettingsIcon },
  ];

  return (
    <aside
      className="flex h-full w-64 shrink-0 flex-col justify-between border-r p-4 select-none"
      style={{
        backgroundColor: "var(--bg-sidebar)",
        borderColor: "var(--border-color)",
      }}
    >
      <div>
        {/* Brand Header */}
        <div className="flex items-center gap-3 pb-4 border-b" style={{ borderColor: "var(--border-color)" }}>
          <img
            src={logoUrl}
            alt="EntengRS Logo"
            className="h-10 w-10 rounded-xl object-cover shadow-md ring-1 ring-white/10"
          />
          <div>
            <div className="text-lg font-bold tracking-tight leading-none">
              <span style={{ color: "var(--text-primary)" }}>Enteng</span>
              <span style={{ color: "var(--accent)" }}>RS</span>
            </div>
            <div className="mt-1 text-[11px] font-medium" style={{ color: "var(--text-muted)" }}>
              v0.1.0 • {arch} • Rust
            </div>
          </div>
        </div>

        {/* Navigation */}
        <div className="mt-4 mb-2 px-2 text-[10px] font-semibold tracking-wider uppercase" style={{ color: "var(--text-muted)" }}>
          {t(lang, "menuMain")}
        </div>
        <nav className="space-y-1">
          {navItems.map(({ id, label, icon: Icon }) => {
            const isActive = active === id;
            return (
              <button
                key={id}
                onClick={() => onSelect(id)}
                className="group relative flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-sm font-medium transition-all cursor-pointer"
                style={{
                  backgroundColor: isActive ? "rgba(242, 110, 34, 0.14)" : "transparent",
                  color: isActive ? "var(--accent)" : "var(--text-secondary)",
                  border: isActive ? "1px solid rgba(242, 110, 34, 0.32)" : "1px solid transparent",
                }}
              >
                {isActive && (
                  <span
                    className="absolute left-0.5 top-2 bottom-2 w-1 rounded-full"
                    style={{ backgroundColor: "var(--accent)" }}
                  />
                )}
                <Icon className="h-4.5 w-4.5 shrink-0 transition-transform duration-200 group-hover:scale-110" />
                <span className="truncate">{label}</span>
              </button>
            );
          })}
        </nav>
      </div>

      {/* Footer Privilege & Quick Toggles */}
      <div className="space-y-2.5 pt-4 border-t" style={{ borderColor: "var(--border-color)" }}>
        {elevated ? (
          <div
            className="flex items-center gap-2 rounded-lg px-3 py-2 text-xs font-semibold"
            style={{
              backgroundColor: "rgba(34, 197, 139, 0.12)",
              color: "#22c58b",
              border: "1px solid rgba(34, 197, 139, 0.28)",
            }}
          >
            <ShieldCheck className="h-4 w-4 shrink-0" />
            <span>{t(lang, "uacAdmin")}</span>
          </div>
        ) : (
          <button
            onClick={onRelaunchAdmin}
            title={t(lang, "relaunchTip")}
            className="flex w-full items-center justify-between gap-2 rounded-lg px-3 py-2 text-xs font-semibold transition hover:opacity-90 cursor-pointer"
            style={{
              backgroundColor: "rgba(56, 189, 248, 0.12)",
              color: "#38bdf8",
              border: "1px solid rgba(56, 189, 248, 0.28)",
            }}
          >
            <span className="flex items-center gap-2">
              <ShieldAlert className="h-4 w-4 shrink-0" />
              <span>{t(lang, "uacUser")}</span>
            </span>
            <span className="rounded bg-sky-500/20 px-1.5 py-0.5 text-[10px]">Admin</span>
          </button>
        )}

        <div className="grid grid-cols-2 gap-2">
          <button
            onClick={onToggleTheme}
            className="flex items-center justify-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition hover:opacity-90 cursor-pointer"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-color)",
              color: "var(--text-primary)",
            }}
          >
            {theme === "Dark" ? <Moon className="h-3.5 w-3.5" /> : <Sun className="h-3.5 w-3.5" />}
            <span>{theme === "Dark" ? t(lang, "themeDarkShort") : t(lang, "themeLightShort")}</span>
          </button>
          <button
            onClick={onToggleLang}
            className="flex items-center justify-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition hover:opacity-90 cursor-pointer"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-color)",
              color: "var(--text-primary)",
            }}
          >
            <span>{lang === "Id" ? "🇮🇩 ID" : "🇺🇸 EN"}</span>
          </button>
        </div>
      </div>
    </aside>
  );
}
