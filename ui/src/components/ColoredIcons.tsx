import type { ReactNode } from "react";
import dashboardIcon from "../assets/icons/dashboard.png";
import tweaksIcon from "../assets/icons/tweaks.png";
import debloatIcon from "../assets/icons/debloat.png";
import cleanerIcon from "../assets/icons/cleaner.png";
import utilitiesIcon from "../assets/icons/utilities.png";
import dnsIcon from "../assets/icons/dns.png";
import restoreIcon from "../assets/icons/restore.png";
import settingsIcon from "../assets/icons/settings.png";
import cpuIcon from "../assets/icons/cpu.png";
import ramIcon from "../assets/icons/ram.png";
import diskIcon from "../assets/icons/disk.png";
import inventoryIcon from "../assets/icons/inventory.png";
import presetShieldIcon from "../assets/icons/preset-shield.png";
import presetBalanceIcon from "../assets/icons/preset-balance.png";
import presetRocketIcon from "../assets/icons/preset-rocket.png";

/**
 * Menu and section glyphs are Microsoft Fluent UI System Icons (Solid 24px) sourced
 * from icon-icons.com — pack "fluent-solid-24px" by Microsoft, MIT license:
 *   https://icon-icons.com/id/pack/fluent-solid-24px/3250
 * The 256x256 PNGs were recolored per module (see assets/icons/*.png).
 * DNS provider brand logos are handled separately in DnsProviderLogo.tsx.
 */

interface IconProps {
  className?: string;
}

function Glyph({ src, className = "h-5 w-5" }: { src: string; className?: string }) {
  return (
    <img
      src={src}
      alt=""
      aria-hidden="true"
      draggable={false}
      className={`${className} shrink-0 select-none object-contain`}
    />
  );
}

export function IconTile({
  children,
  tone = "orange",
  className = "",
}: {
  children: ReactNode;
  tone?: "orange" | "sky" | "emerald" | "violet" | "amber" | "rose" | "cyan";
  className?: string;
}) {
  const toneMap: Record<string, string> = {
    orange: "bg-gradient-to-br from-orange-500/25 to-amber-500/10 ring-orange-400/30",
    sky: "bg-gradient-to-br from-sky-500/25 to-cyan-500/10 ring-sky-400/30",
    emerald: "bg-gradient-to-br from-emerald-500/25 to-teal-500/10 ring-emerald-400/30",
    violet: "bg-gradient-to-br from-violet-500/25 to-fuchsia-500/10 ring-violet-400/30",
    amber: "bg-gradient-to-br from-amber-500/25 to-yellow-500/10 ring-amber-400/30",
    rose: "bg-gradient-to-br from-rose-500/25 to-orange-500/10 ring-rose-400/30",
    cyan: "bg-gradient-to-br from-cyan-500/25 to-blue-500/10 ring-cyan-400/30",
  };
  return (
    <span
      className={`inline-flex items-center justify-center rounded-xl ring-1 shrink-0 transition-transform duration-200 ${toneMap[tone]} ${className}`}
    >
      {children}
    </span>
  );
}

export function DashboardIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={dashboardIcon} className={className} />;
}

export function TweaksIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={tweaksIcon} className={className} />;
}

export function DebloatIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={debloatIcon} className={className} />;
}

export function CleanerIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={cleanerIcon} className={className} />;
}

export function UtilitiesIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={utilitiesIcon} className={className} />;
}

export function DnsIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={dnsIcon} className={className} />;
}

export function RestoreIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={restoreIcon} className={className} />;
}

export function SettingsIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={settingsIcon} className={className} />;
}

export function CpuChipIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={cpuIcon} className={className} />;
}

export function RamModuleIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={ramIcon} className={className} />;
}

export function DiskDriveIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={diskIcon} className={className} />;
}

export function InventoryAppsIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={inventoryIcon} className={className} />;
}

export function PresetShieldIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={presetShieldIcon} className={className} />;
}

export function PresetBalanceIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={presetBalanceIcon} className={className} />;
}

export function PresetRocketIcon({ className = "h-5 w-5" }: IconProps) {
  return <Glyph src={presetRocketIcon} className={className} />;
}
