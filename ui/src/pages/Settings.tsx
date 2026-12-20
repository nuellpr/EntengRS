import type { AppInfoDto, Language, ThemeMode } from "../lib/tauri";
import { t } from "../lib/i18n";

interface SettingsProps {
  info: AppInfoDto | null;
  language: Language;
  theme: ThemeMode;
  onChangeLanguage: (lang: Language) => void;
  onChangeTheme: (theme: ThemeMode) => void;
}

export function Settings({
  info,
  language,
  theme,
  onChangeLanguage,
  onChangeTheme,
}: SettingsProps) {
  const lang = language;
  return (
    <div className="space-y-6">
      <header>
        <h1 className="text-2xl font-bold tracking-tight" style={{ color: "var(--text-primary)" }}>
          {t(lang, "settingsTitle")}
        </h1>
        <p className="mt-1 text-sm" style={{ color: "var(--text-secondary)" }}>
          {t(lang, "settingsSubtitle")}
        </p>
      </header>

      {/* Theme Selector with Miniature Previews */}
      <div
        className="rounded-2xl border p-5 space-y-4"
        style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
      >
        <h2 className="text-sm font-bold" style={{ color: "var(--text-primary)" }}>
          {t(lang, "settingsThemeSection")}
        </h2>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {[
            {
              id: "Dark" as const,
              title: t(lang, "darkTheme"),
              desc: t(lang, "settingsDarkDesc"),
              bg: "#0d131f",
              sidebar: "#101725",
              card: "#151d2c",
              accent: "#f26e22",
            },
            {
              id: "Light" as const,
              title: t(lang, "lightTheme"),
              desc: t(lang, "settingsLightDesc"),
              bg: "#f3f5f9",
              sidebar: "#ffffff",
              card: "#ffffff",
              accent: "#d45520",
            },
          ].map((sw) => {
            const active = theme === sw.id;
            return (
              <button
                key={sw.id}
                onClick={() => onChangeTheme(sw.id)}
                className="rounded-2xl border p-4 text-left transition cursor-pointer"
                style={{
                  backgroundColor: active ? "var(--bg-elevated)" : "var(--bg-card)",
                  borderColor: active ? sw.accent : "var(--border-color)",
                }}
              >
                {/* Mini Preview */}
                <div
                  className="flex h-20 w-full overflow-hidden rounded-xl border p-1.5 gap-1.5"
                  style={{ backgroundColor: sw.bg, borderColor: "var(--border-color)" }}
                >
                  <div className="w-10 rounded-lg p-1.5 space-y-1" style={{ backgroundColor: sw.sidebar }}>
                    <div className="h-2 w-full rounded" style={{ backgroundColor: sw.accent }} />
                    <div className="h-1.5 w-3/4 rounded bg-slate-500/30" />
                    <div className="h-1.5 w-2/3 rounded bg-slate-500/20" />
                  </div>
                  <div className="flex-1 space-y-1.5">
                    <div className="flex items-center justify-between rounded-lg p-2" style={{ backgroundColor: sw.card }}>
                      <div className="h-3 w-3 rounded-full bg-emerald-400" />
                      <div className="h-2.5 w-10 rounded" style={{ backgroundColor: sw.accent }} />
                    </div>
                    <div className="grid grid-cols-2 gap-1.5">
                      <div className="h-6 rounded-lg" style={{ backgroundColor: sw.card }} />
                      <div className="h-6 rounded-lg" style={{ backgroundColor: sw.card }} />
                    </div>
                  </div>
                </div>

                <div className="mt-3 flex items-center justify-between">
                  <span className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
                    {sw.title}
                  </span>
                  {active && (
                    <span className="rounded-full px-2 py-0.5 text-[10px] font-bold" style={{ backgroundColor: `${sw.accent}22`, color: sw.accent }}>
                      {t(lang, "settingsActive")}
                    </span>
                  )}
                </div>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  {sw.desc}
                </p>
              </button>
            );
          })}
        </div>
      </div>

      {/* Language Selector */}
      <div
        className="rounded-2xl border p-5 space-y-4"
        style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)" }}
      >
        <h2 className="text-sm font-bold" style={{ color: "var(--text-primary)" }}>
          {t(lang, "settingsLangSection")}
        </h2>
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          {[
            { id: "Id" as const, title: "Bahasa Indonesia", desc: t(lang, "settingsLangIdDesc") },
            { id: "En" as const, title: "English", desc: t(lang, "settingsLangEnDesc") },
          ].map((item) => {
            const active = language === item.id;
            return (
              <button
                key={item.id}
                onClick={() => onChangeLanguage(item.id)}
                className="rounded-xl border p-4 text-left cursor-pointer"
                style={{
                  backgroundColor: active ? "var(--bg-elevated)" : "var(--bg-card)",
                  borderColor: active ? "var(--accent)" : "var(--border-color)",
                }}
              >
                <div className="font-semibold text-sm" style={{ color: "var(--text-primary)" }}>
                  {item.title}
                </div>
                <div className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  {item.desc}
                </div>
              </button>
            );
          })}
        </div>
      </div>

      {/* Runtime Info */}
      {info && (
        <div
          className="rounded-2xl border p-5 text-xs space-y-2"
          style={{ backgroundColor: "var(--bg-card)", borderColor: "var(--border-color)", color: "var(--text-secondary)" }}
        >
          <div className="font-bold text-sm" style={{ color: "var(--text-primary)" }}>
            {t(lang, "settingsRuntimeTitle")}
          </div>
          <div>{t(lang, "settingsRuntimeVersion", { version: info.version, arch: info.arch })}</div>
          <div>
            {t(lang, "settingsRuntimeBuild", {
              build: info.capabilities.os_build,
              is64: String(info.capabilities.is_64bit),
            })}
          </div>
          <div className="font-mono">{t(lang, "settingsRuntimeData", { dir: info.data_dir })}</div>
        </div>
      )}

      <div className="space-y-1 px-1 text-[11px]" style={{ color: "var(--text-muted)" }}>
        <p>
          {t(lang, "settingsCreditBefore")}
          <a
            href="https://icon-icons.com/id/pack/vector-logo/2699"
            target="_blank"
            rel="noreferrer"
            className="underline hover:opacity-80"
          >
            icon-icons.com
          </a>
          {t(lang, "settingsCreditAfter")}
        </p>
        <p>
          {t(lang, "settingsIconCreditBefore")}
          <a
            href="https://icon-icons.com/id/pack/fluent-solid-24px/3250"
            target="_blank"
            rel="noreferrer"
            className="underline hover:opacity-80"
          >
            fluent-solid-24px
          </a>
          {t(lang, "settingsIconCreditAfter")}
        </p>
      </div>
    </div>
  );
}
