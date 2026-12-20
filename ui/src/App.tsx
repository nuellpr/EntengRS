import { useEffect, useState, useCallback, useRef } from "react";
import { Sidebar, type NavTab } from "./components/Sidebar";
import { PreviewModal } from "./components/PreviewModal";
import { Dashboard } from "./pages/Dashboard";
import { Tweaks } from "./pages/Tweaks";
import { Debloat } from "./pages/Debloat";
import { Cleaner } from "./pages/Cleaner";
import { Utilities } from "./pages/Utilities";
import { DnsManager } from "./pages/DnsManager";
import { RestoreHistory } from "./pages/RestoreHistory";
import { Settings } from "./pages/Settings";
import { t } from "./lib/i18n";
import {
  callBackend,
  formatBytes,
  type ActionExecutionDto,
  type ActionPreview,
  type AppInfoDto,
  type CleanerCategoryScan,
  type CleanupResult,
  type DnsPingResult,
  type DnsProvider,
  type Language,
  type LiveTelemetryDto,
  type PowerPlanInfo,
  type PresetBatchResultDto,
  type RepairSummary,
  type RestorePointEntry,
  type ScanResultDto,
  type SessionActionDetailDto,
  type SessionRecord,
  type StartupEntry,
  type ThemeMode,
  type TweakCatalogItem,
  type UwpAppInfo,
} from "./lib/tauri";

export function App() {
  const [tab, setTab] = useState<NavTab>("dashboard");
  const [info, setInfo] = useState<AppInfoDto | null>(null);
  const [language, setLanguage] = useState<Language>("Id");
  const [theme, setTheme] = useState<ThemeMode>("Dark");

  const [scan, setScan] = useState<ScanResultDto | null>(null);
  const [liveTelemetry, setLiveTelemetry] = useState<LiveTelemetryDto | null>(null);
  const [scanning, setScanning] = useState(false);
  const [scanProgress, setScanProgress] = useState(0);

  const [tweaks, setTweaks] = useState<TweakCatalogItem[]>([]);
  const [cleanerCats, setCleanerCats] = useState<CleanerCategoryScan[]>([]);
  const [cleanerScanning, setCleanerScanning] = useState(false);
  const [cleanerProgress, setCleanerProgress] = useState(0);
  const [dnsPresets, setDnsPresets] = useState<DnsProvider[]>([]);
  const [currentDns, setCurrentDns] = useState<string[]>([]);
  const [powerPlans, setPowerPlans] = useState<PowerPlanInfo[]>([]);
  const [sessions, setSessions] = useState<SessionRecord[]>([]);
  const [restorePoints, setRestorePoints] = useState<RestorePointEntry[]>([]);

  const [preview, setPreview] = useState<ActionPreview | null>(null);
  const [pendingAction, setPendingAction] = useState<(() => Promise<void>) | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [toast, setToast] = useState<{ msg: string; ok: boolean } | null>(null);
  const confirmResolver = useRef<((ok: boolean) => void) | null>(null);

  const notify = (msg: string, ok = true) => {
    setToast({ msg, ok });
    setTimeout(() => setToast(null), 4500);
  };

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme === "Light" ? "light" : "dark");
  }, [theme]);

  const loadInitial = useCallback(async () => {
    try {
      const appInfo = await callBackend<AppInfoDto>("get_app_info");
      setInfo(appInfo);
      setLanguage(appInfo.preferences.language);
      setTheme(appInfo.preferences.theme);

      const [tw, dnsP, curDns, plans, sess] = await Promise.all([
        callBackend<TweakCatalogItem[]>("get_tweaks", { lang: appInfo.preferences.language }),
        callBackend<DnsProvider[]>("get_dns_presets"),
        callBackend<string[]>("get_current_dns"),
        callBackend<PowerPlanInfo[]>("get_power_plans"),
        callBackend<SessionRecord[]>("list_history_sessions"),
      ]);
      setTweaks(tw);
      setDnsPresets(dnsP);
      setCurrentDns(curDns);
      setPowerPlans(plans);
      setSessions(sess);
    } catch {
      // Browser preview fallback when outside Tauri desktop runtime
    }
  }, []);

  useEffect(() => {
    loadInitial();
  }, [loadInitial]);

  useEffect(() => {
    if (tab !== "dashboard") return;
    let cancelled = false;
    const pollTelemetry = async () => {
      try {
        const res = await callBackend<LiveTelemetryDto>("get_live_telemetry");
        if (!cancelled) setLiveTelemetry(res);
      } catch {
        // ignore outside Tauri
      }
    };
    pollTelemetry();
    const id = setInterval(pollTelemetry, 1500);
    return () => {
      cancelled = true;
      clearInterval(id);
    };
  }, [tab]);

  const persistPrefs = async (nextLang: Language, nextTheme: ThemeMode) => {
    const langChanged = nextLang !== language;
    setLanguage(nextLang);
    setTheme(nextTheme);
    try {
      await callBackend("save_preferences", {
        preferences: { language: nextLang, theme: nextTheme },
      });
    } catch {
      // ignore outside Tauri
    }
    if (langChanged) {
      try {
        const tw = await callBackend<TweakCatalogItem[]>("get_tweaks", { lang: nextLang });
        setTweaks(tw);
        if (scan) {
          const res = await callBackend<ScanResultDto>("scan_system", { lang: nextLang, recordSession: false });
          setScan(res);
        }
      } catch {
        // ignore outside Tauri
      }
    }
  };

  const handleScan = async () => {
    setScanning(true);
    setScanProgress(1);
    const timer = setInterval(() => {
      setScanProgress((prev) => {
        if (prev >= 94) return 94;
        const step = prev < 35 ? 6 : prev < 70 ? 4 : 2;
        return Math.min(94, prev + step);
      });
    }, 85);

    try {
      const res = await callBackend<ScanResultDto>("scan_system", { lang: language, recordSession: true });
      clearInterval(timer);
      setScanProgress(100);
      await new Promise((r) => setTimeout(r, 280));
      setScan(res);
      notify(t(language, "toastScanDone", { score: res.report.score }));
    } catch (err) {
      clearInterval(timer);
      notify(String(err), false);
    } finally {
      setScanning(false);
    }
  };

  const showPreview = (p: ActionPreview, onConfirmFn?: () => Promise<void>): Promise<boolean> => {
    confirmResolver.current?.(false);
    setPreview(p);
    setPendingAction(() => onConfirmFn ?? null);
    return new Promise<boolean>((resolve) => {
      confirmResolver.current = resolve;
    });
  };

  const handlePreview = async (
    actionKey: string,
    targetSummary: string,
    expectedImpact: string,
    onConfirmFn?: () => Promise<void>,
  ): Promise<boolean> => {
    try {
      const p = await callBackend<ActionPreview>("preview_action", {
        actionKey,
        targetSummary,
        initialState: "ready",
        expectedImpact,
        lang: language,
      });
      return showPreview(p, onConfirmFn);
    } catch (err) {
      notify(String(err), false);
      return false;
    }
  };

  const handleTweakPreview = async (tweak: TweakCatalogItem): Promise<boolean> => {
    try {
      const p = await callBackend<ActionPreview>("preview_tweak", {
        tweakId: tweak.id,
        lang: language,
      });
      return showPreview(p, async () => {
        const res = await callBackend<ActionExecutionDto>("apply_tweak_by_id", {
          tweakId: tweak.id,
          expectedFingerprint: p.state_fingerprint,
          lang: language,
        });
        notify(res.message);
      });
    } catch (err) {
      notify(String(err), false);
      return false;
    }
  };

  const handleStartupPreview = async (entry: StartupEntry): Promise<boolean> => {
    try {
      const p = await callBackend<ActionPreview>("preview_startup_item", {
        hiveKey: entry.location,
        name: entry.name,
        command: entry.command,
        lang: language,
      });
      return showPreview(p, async () => {
        const res = await callBackend<ActionExecutionDto>("disable_startup_item", {
          hiveKey: entry.location,
          name: entry.name,
          command: entry.command,
          expectedFingerprint: p.state_fingerprint,
          lang: language,
        });
        notify(res.message);
        setScan((prev) =>
          prev
            ? {
                ...prev,
                snapshot: {
                  ...prev.snapshot,
                  startup_entries: prev.snapshot.startup_entries.filter(
                    (s) => !(s.name === entry.name && s.location === entry.location),
                  ),
                },
              }
            : prev,
        );
      });
    } catch (err) {
      notify(String(err), false);
      return false;
    }
  };

  const refreshHistory = async () => {
    try {
      await callBackend("reconcile_history");
      const [sess, rps] = await Promise.all([
        callBackend<SessionRecord[]>("list_history_sessions"),
        callBackend<RestorePointEntry[]>("get_restore_points"),
      ]);
      setSessions(sess);
      setRestorePoints(rps);
    } catch (err) {
      notify(String(err), false);
    }
  };

  return (
    <div className="flex h-screen w-screen overflow-hidden">
      <Sidebar
        active={tab}
        onSelect={(next) => {
          setTab(next);
          if (next === "restore") {
            refreshHistory();
          }
        }}
        lang={language}
        theme={theme}
        elevated={info?.elevated ?? false}
        arch={info?.arch ?? "x86_64"}
        onToggleTheme={() => persistPrefs(language, theme === "Dark" ? "Light" : "Dark")}
        onToggleLang={() => persistPrefs(language === "Id" ? "En" : "Id", theme)}
        onRelaunchAdmin={async () => {
          try {
            await callBackend("relaunch_as_admin");
          } catch (err) {
            notify(String(err), false);
          }
        }}
      />

      <main className="relative flex-1 overflow-y-auto p-7">
        {toast && (
          <div
            className="fixed right-6 bottom-6 z-40 rounded-xl border px-4 py-3 text-xs font-semibold shadow-xl"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: toast.ok ? "#22c58b" : "#ef4444",
              color: toast.ok ? "#22c58b" : "#ef4444",
            }}
          >
            {toast.msg}
          </div>
        )}

        <div className="mx-auto max-w-6xl">
          {tab === "dashboard" && (
            <Dashboard
              lang={language}
              scan={scan}
              liveTelemetry={liveTelemetry}
              scanning={scanning}
              scanProgress={scanProgress}
              onScan={handleScan}
              onPreviewAction={(key, title, rationale) =>
                handlePreview(key, title, rationale, async () => {
                  const targetTab: NavTab =
                    key.startsWith("lightener.startup") || key.startsWith("lightener.appx")
                      ? "debloat"
                      : key.startsWith("lightener.cleanup")
                        ? "cleaner"
                        : key.startsWith("lightener.settings")
                          ? "tweaks"
                          : "utilities";
                  setTab(targetTab);
                  notify(t(language, "toastOpeningModule", { title }));
                })
              }
            />
          )}

          {tab === "tweaks" && (
            <Tweaks
              lang={language}
              tweaks={tweaks}
              osBuild={info?.capabilities.os_build ?? 19045}
              onPreviewTweak={(tweak) => {
                void handleTweakPreview(tweak);
              }}
              onApplyPreset={async (preset) => {
                const titleKey =
                  preset === "Safe"
                    ? "tweaksPresetSafeTitle"
                    : preset === "Balanced"
                      ? "tweaksPresetBalancedTitle"
                      : "tweaksPresetMaxTitle";
                const descKey =
                  preset === "Safe"
                    ? "tweaksPresetSafeDesc"
                    : preset === "Balanced"
                      ? "tweaksPresetBalancedDesc"
                      : "tweaksPresetMaxDesc";
                await handlePreview(
                  "lightener.settings",
                  t(language, titleKey),
                  t(language, descKey),
                  async () => {
                    const res = await callBackend<PresetBatchResultDto>("apply_preset_tweaks", {
                      preset,
                      lang: language,
                    });
                    const parts = [
                      t(language, "toastPresetApplied", { applied: res.applied, total: res.total }),
                    ];
                    if (res.skipped_admin > 0)
                      parts.push(t(language, "toastPresetSkippedAdmin", { count: res.skipped_admin }));
                    if (res.failed > 0)
                      parts.push(t(language, "toastPresetFailed", { count: res.failed }));
                    if (res.metrics?.improvement_detected) {
                      parts.push(
                        t(language, "toastPresetMetrics", {
                          ram: Math.max(0, res.metrics.ram_saved_mb),
                          proc: Math.max(0, res.metrics.processes_reduced),
                        }),
                      );
                    }
                    notify(
                      t(language, "toastPresetSummary", { preset: res.preset, detail: parts.join(", ") }),
                      res.failed === 0,
                    );
                  },
                );
              }}
              onRestartExplorer={async () => {
                try {
                  const msg = await callBackend<string>("restart_explorer", { lang: language });
                  notify(msg);
                } catch (err) {
                  notify(String(err), false);
                }
              }}
              onApplyTweak={async (tweak) => {
                await handleTweakPreview(tweak);
              }}
            />
          )}

          {tab === "debloat" && (
            <Debloat
              lang={language}
              apps={scan?.snapshot.uwp_apps ?? []}
              startups={scan?.snapshot.startup_entries ?? []}
              onRefreshScan={handleScan}
              onDebloatApp={async (app: UwpAppInfo) => {
                await handlePreview("lightener.appx", app.name, app.package_full_name, async () => {
                  const res = await callBackend<ActionExecutionDto>("debloat_uwp_app", {
                    name: app.name,
                    packageFullName: app.package_full_name,
                    category: "Safe",
                    installManifestPath: null,
                    lang: language,
                  });
                  notify(res.message);
                  setScan((prev) =>
                    prev
                      ? {
                          ...prev,
                          snapshot: {
                            ...prev.snapshot,
                            uwp_apps: prev.snapshot.uwp_apps.filter(
                              (a) => a.package_full_name !== app.package_full_name,
                            ),
                          },
                        }
                      : prev,
                  );
                });
              }}
              onDisableStartup={async (entry: StartupEntry) => {
                await handleStartupPreview(entry);
              }}
            />
          )}

          {tab === "cleaner" && (
            <Cleaner
              lang={language}
              categories={cleanerCats}
              scanning={cleanerScanning}
              scanProgress={cleanerProgress}
              onScanCleaner={async () => {
                setCleanerScanning(true);
                setCleanerProgress(1);
                const timer = window.setInterval(() => {
                  setCleanerProgress((p) => (p < 94 ? Math.min(94, p + (p < 50 ? 7 : 3)) : p));
                }, 90);
                try {
                  const res = await callBackend<CleanerCategoryScan[]>("scan_cleaner");
                  window.clearInterval(timer);
                  setCleanerProgress(100);
                  setCleanerCats(res);
                  await new Promise((r) => setTimeout(r, 350));
                } catch (err) {
                  window.clearInterval(timer);
                  notify(String(err), false);
                } finally {
                  setCleanerScanning(false);
                }
              }}
              onCleanCategory={async (cat) => {
                await handlePreview(
                  "lightener.cleanup",
                  cat.name,
                  t(language, "cleanerMovingFiles"),
                  async () => {
                    try {
                      const res = await callBackend<CleanupResult>("run_cleaner_recycle_bin", {
                        categoryId: cat.id,
                        files: cat.file_paths,
                        lang: language,
                      });
                      const skippedNote =
                        res.files_skipped && res.files_skipped > 0
                          ? t(language, "toastCleanerSkipped", { count: res.files_skipped })
                          : "";
                      notify(
                        t(language, "toastCleanerMoved", {
                          files: res.files_moved,
                          size: formatBytes(res.bytes_reclaimed),
                          skipped: skippedNote,
                        }),
                      );
                      const refreshed = await callBackend<CleanerCategoryScan[]>("scan_cleaner");
                      setCleanerCats(refreshed);
                    } catch (err) {
                      notify(String(err), false);
                    }
                  },
                );
              }}
            />
          )}

          {tab === "utilities" && (
            <Utilities
              lang={language}
              powerPlans={powerPlans}
              onRunIntegrity={async (tool) => {
                const key =
                  tool === "sfc"
                    ? "repair.sfc"
                    : tool === "dism"
                      ? "repair.dism"
                      : "repair.chkdsk_readonly";
                const holder: { value?: RepairSummary } = {};
                const ok = await handlePreview(
                  key,
                  tool.toUpperCase(),
                  t(language, "utilLogRunningTool", { tool: tool.toUpperCase() }),
                  async () => {
                    holder.value = await callBackend<RepairSummary>("run_integrity_tool", {
                      toolId: tool,
                      driveLetter: tool === "chkdsk" ? "C:" : null,
                      lang: language,
                    });
                  },
                );
                if (!ok || !holder.value) throw new Error(t(language, "utilLogCancelled"));
                return holder.value;
              }}
              onRunWindowsUpdate={async () => {
                const holder: { msg?: string } = {};
                const ok = await handlePreview(
                  "repair.windows_update",
                  "Windows Update",
                  t(language, "utilWuDesc"),
                  async () => {
                    const res = await callBackend<ActionExecutionDto>("run_windows_update_repair", {
                      lang: language,
                    });
                    holder.msg = res.message;
                  },
                );
                if (!ok) throw new Error(t(language, "utilLogCancelled"));
                return holder.msg ?? "";
              }}
              onRunNetworkRepair={async () => {
                const holder: { msg?: string } = {};
                const ok = await handlePreview(
                  "repair.network",
                  t(language, "utilNetTitle"),
                  t(language, "utilNetDesc"),
                  async () => {
                    const res = await callBackend<ActionExecutionDto>("run_network_repair", {
                      lang: language,
                    });
                    holder.msg = res.message;
                  },
                );
                if (!ok) throw new Error(t(language, "utilLogCancelled"));
                return holder.msg ?? "";
              }}
              onRunShellRepair={async () => {
                const holder: { msg?: string } = {};
                const ok = await handlePreview(
                  "repair.shell",
                  t(language, "utilShellTitle"),
                  t(language, "utilShellDesc"),
                  async () => {
                    const res = await callBackend<ActionExecutionDto>("run_shell_repair", {
                      repairStore: true,
                      lang: language,
                    });
                    holder.msg = res.message;
                  },
                );
                if (!ok) throw new Error(t(language, "utilLogCancelled"));
                return holder.msg ?? "";
              }}
              onSwitchPowerPlan={async (guid) => {
                try {
                  await callBackend("switch_power_plan", { guid });
                  const plans = await callBackend<PowerPlanInfo[]>("get_power_plans");
                  setPowerPlans(plans);
                  notify(t(language, "toastPowerPlanSwitched"));
                } catch (err) {
                  notify(String(err), false);
                }
              }}
            />
          )}

          {tab === "dns" && (
            <DnsManager
              lang={language}
              presets={dnsPresets}
              currentDns={currentDns}
              onPingAll={() => callBackend<DnsPingResult[]>("ping_dns")}
              onApplyDns={async (primary, secondary) => {
                try {
                  const msg = await callBackend<string>("apply_dns", {
                    primary,
                    secondary: secondary ?? null,
                    lang: language,
                  });
                  const cur = await callBackend<string[]>("get_current_dns");
                  setCurrentDns(cur);
                  notify(msg);
                } catch (err) {
                  notify(String(err), false);
                }
              }}
              onResetDhcp={async () => {
                try {
                  const msg = await callBackend<string>("reset_dns_dhcp", { lang: language });
                  const cur = await callBackend<string[]>("get_current_dns");
                  setCurrentDns(cur);
                  notify(msg);
                } catch (err) {
                  notify(String(err), false);
                }
              }}
              onFlushDns={async () => {
                try {
                  const msg = await callBackend<string>("flush_dns", { lang: language });
                  notify(msg);
                } catch (err) {
                  notify(String(err), false);
                }
              }}
            />
          )}

          {tab === "restore" && (
            <RestoreHistory
              lang={language}
              sessions={sessions}
              restorePoints={restorePoints}
              onRefresh={refreshHistory}
              onSelectSession={(sid) =>
                callBackend<SessionActionDetailDto[]>("get_session_details", { sessionId: sid })
              }
              onRollbackAction={async (aid) => {
                try {
                  const msg = await callBackend<string>("rollback_history_action", {
                    actionId: aid,
                    lang: language,
                  });
                  notify(msg);
                  await refreshHistory();
                } catch (err) {
                  notify(String(err), false);
                }
              }}
              onCreateRestorePoint={async (desc) => {
                try {
                  const rp = await callBackend<string>("create_system_restore_point", {
                    description: desc,
                    lang: language,
                  });
                  notify(t(language, "toastRestorePointCreated", { name: rp }));
                  await refreshHistory();
                } catch (err) {
                  notify(String(err), false);
                }
              }}
            />
          )}

          {tab === "settings" && (
            <Settings
              info={info}
              language={language}
              theme={theme}
              onChangeLanguage={(l) => persistPrefs(l, theme)}
              onChangeTheme={(th) => persistPrefs(language, th)}
            />
          )}
        </div>
      </main>

      <PreviewModal
        lang={language}
        preview={preview}
        onClose={() => {
          setPreview(null);
          setPendingAction(null);
          confirmResolver.current?.(false);
          confirmResolver.current = null;
        }}
        confirming={confirming}
        onConfirm={
          pendingAction
            ? async () => {
                setConfirming(true);
                try {
                  await pendingAction();
                  confirmResolver.current?.(true);
                } catch (err) {
                  notify(String(err), false);
                  confirmResolver.current?.(false);
                } finally {
                  confirmResolver.current = null;
                  setConfirming(false);
                  setPreview(null);
                  setPendingAction(null);
                }
              }
            : undefined
        }
      />
    </div>
  );
}
export default App;
