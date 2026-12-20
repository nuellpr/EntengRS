interface HealthGaugeProps {
  score: number | null;
  label: string;
  scanning?: boolean;
  scanProgress?: number;
  scanningLabel?: string;
}

export function HealthGauge({
  score,
  label,
  scanning,
  scanProgress = 0,
  scanningLabel = "Memindai",
}: HealthGaugeProps) {
  const displayValue = scanning ? scanProgress : score;
  const radius = 56;
  const circumference = 2 * Math.PI * radius;
  const arcFraction = 240 / 360;
  const arcLength = circumference * arcFraction;
  const activeLength =
    displayValue !== null ? arcLength * Math.max(0, Math.min(1, displayValue / 100)) : 0;

  const color = scanning
    ? "#38bdf8"
    : score === null
      ? "#6c7c94"
      : score >= 85
        ? "#22c58b"
        : score >= 60
          ? "#f59e0b"
          : "#ef4444";

  return (
    <div className="relative flex flex-col items-center justify-center w-40 h-36 shrink-0">
      <svg className="w-36 h-36 -rotate-[210deg]" viewBox="0 0 140 140">
        <circle
          cx="70"
          cy="70"
          r={radius}
          fill="none"
          stroke="var(--border-color)"
          strokeWidth="10"
          strokeLinecap="round"
          strokeDasharray={`${arcLength} ${circumference}`}
        />
        {displayValue !== null && (
          <circle
            cx="70"
            cy="70"
            r={radius}
            fill="none"
            stroke={color}
            strokeWidth="10"
            strokeLinecap="round"
            strokeDasharray={`${activeLength} ${circumference}`}
            style={{
              filter: `drop-shadow(0 0 8px ${color}66)`,
              transition: "stroke-dasharray 0.2s ease",
            }}
          />
        )}
      </svg>
      <div className="absolute inset-0 flex flex-col items-center justify-center pt-1">
        <span className="text-3xl font-bold tracking-tight" style={{ color }}>
          {scanning ? `${scanProgress}%` : score !== null ? score : "—"}
        </span>
        <span className="text-[11px] font-medium" style={{ color: "var(--text-muted)" }}>
          {scanning ? scanningLabel : "/ 100"}
        </span>
        <span
          className="mt-1.5 text-[11px] font-semibold text-center px-2"
          style={{ color: "var(--text-secondary)" }}
        >
          {label}
        </span>
      </div>
    </div>
  );
}
