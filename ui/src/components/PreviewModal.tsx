import { useEffect } from "react";
import { ShieldCheck, AlertTriangle, RotateCcw, X, Check } from "lucide-react";
import type { ActionPreview, Language } from "../lib/tauri";
import { localizeRecoveryLabel, t } from "../lib/i18n";

interface PreviewModalProps {
  lang: Language;
  preview: ActionPreview | null;
  onClose: () => void;
  onConfirm?: () => void;
  confirming?: boolean;
}

export function PreviewModal({ lang, preview, onClose, onConfirm, confirming }: PreviewModalProps) {
  useEffect(() => {
    if (!preview) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !confirming) {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [preview, confirming, onClose]);

  if (!preview) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-xs p-4"
      role="dialog"
      aria-modal="true"
      aria-label={t(lang, "previewTitle")}
    >
      <div
        className="w-full max-w-lg rounded-2xl border p-6 shadow-2xl"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-color)",
        }}
      >
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-sky-500/15 text-sky-400">
              <ShieldCheck className="h-5 w-5" />
            </div>
            <div>
              <h3 className="text-base font-bold" style={{ color: "var(--text-primary)" }}>
                {t(lang, "previewTitle")}
              </h3>
              <p className="text-xs font-mono" style={{ color: "var(--text-muted)" }}>
                {preview.action_key}
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            aria-label={t(lang, "previewClose")}
            className="rounded-lg p-1.5 hover:bg-white/10 cursor-pointer"
            style={{ color: "var(--text-muted)" }}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-5 space-y-3 text-sm">
          <div
            className="rounded-xl border p-3"
            style={{ backgroundColor: "var(--bg-elevated)", borderColor: "var(--border-color)" }}
          >
            <div className="text-xs font-semibold uppercase" style={{ color: "var(--text-muted)" }}>
              {t(lang, "previewTargetImpact")}
            </div>
            <div className="mt-1 font-medium" style={{ color: "var(--text-primary)" }}>
              {preview.target_summary}
            </div>
            <div className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
              {preview.expected_impact}
            </div>
          </div>

          <div className="flex flex-wrap gap-2">
            <span
              className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-xs font-semibold"
              style={{
                backgroundColor: preview.requires_uac
                  ? "rgba(245, 158, 11, 0.14)"
                  : "rgba(34, 197, 139, 0.14)",
                color: preview.requires_uac ? "#f59e0b" : "#22c58b",
              }}
            >
              <AlertTriangle className="h-3.5 w-3.5" />
              {preview.requires_uac ? t(lang, "previewRequiresUac") : t(lang, "previewNoUac")}
            </span>
            <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2.5 py-1 text-xs font-semibold text-emerald-400">
              <RotateCcw className="h-3.5 w-3.5" />
              {localizeRecoveryLabel(lang, preview.recovery_method_label)}
            </span>
          </div>

          {preview.prerequisites.length > 0 && (
            <div className="text-xs" style={{ color: "var(--text-secondary)" }}>
              <span className="font-semibold">{t(lang, "previewPrereqs")}</span>
              {preview.prerequisites.join(" • ")}
            </div>
          )}

          <div className="text-[11px] font-mono truncate" style={{ color: "var(--text-muted)" }}>
            Fingerprint SHA-256: {preview.state_fingerprint}
          </div>
        </div>

        <div className="mt-6 flex justify-end gap-2.5">
          <button
            onClick={onClose}
            className="rounded-lg border px-4 py-2 text-xs font-semibold cursor-pointer"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-color)",
              color: "var(--text-primary)",
            }}
          >
            {t(lang, "previewClose")}
          </button>
          {onConfirm && (
            <button
              onClick={onConfirm}
              disabled={confirming}
              className="inline-flex items-center gap-1.5 rounded-lg px-4 py-2 text-xs font-semibold text-white cursor-pointer disabled:opacity-50"
              style={{ backgroundColor: "var(--accent)" }}
            >
              <Check className="h-3.5 w-3.5" />
              {confirming ? t(lang, "applying") : t(lang, "previewConfirmApply")}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
