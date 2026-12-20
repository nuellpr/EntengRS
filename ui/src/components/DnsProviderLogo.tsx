import { DnsIcon, IconTile } from "./ColoredIcons";
import cloudflareLogo from "../assets/dns/cloudflare.png";
import googleLogo from "../assets/dns/google.png";
import quad9Logo from "../assets/dns/quad9.png";
import adguardLogo from "../assets/dns/adguard.png";
import opendnsLogo from "../assets/dns/opendns.png";

/**
 * Brand logos for the built-in DNS providers, sourced from icon-icons.com
 * (pack "vector-logo" / author vectorlogozone, https://icon-icons.com/id/pack/vector-logo/2699):
 *   - Cloudflare : https://icon-icons.com/id/icon/cloudflare-logo/170372
 *   - Google     : https://icon-icons.com/id/icon/google-logo/169090
 *   - Quad9      : https://icon-icons.com/id/icon/quad9-logo/170815
 *   - AdGuard    : https://icon-icons.com/id/icon/adguard-logo/167905
 *   - OpenDNS    : https://icon-icons.com/id/icon/opendns-logo/169887
 * Each PNG is 256x256 RGBA, downloaded from images.icon-icons.com (PNG/256).
 */
export const DNS_PROVIDER_LOGOS: Record<string, string> = {
  cloudflare: cloudflareLogo,
  google: googleLogo,
  quad9: quad9Logo,
  adguard: adguardLogo,
  opendns: opendnsLogo,
};

interface DnsProviderLogoProps {
  id: string;
  name: string;
  size?: "sm" | "md";
  active?: boolean;
}

/**
 * Renders the brand mark of a DNS provider on a light tile so it stays legible
 * in both dark and light themes. Falls back to the generic globe glyph for
 * providers without a mapped logo.
 */
export function DnsProviderLogo({ id, name, size = "md", active = false }: DnsProviderLogoProps) {
  const src = DNS_PROVIDER_LOGOS[id];
  const box = size === "sm" ? "h-5 w-5 rounded-md p-[3px]" : "h-8 w-8 rounded-xl p-1.5";

  if (!src) {
    return (
      <IconTile tone={active ? "emerald" : "sky"} className={size === "sm" ? "h-5 w-5 rounded-md" : "h-8 w-8"}>
        <DnsIcon className={size === "sm" ? "h-3.5 w-3.5" : "h-4.5 w-4.5"} />
      </IconTile>
    );
  }

  return (
    <span
      className={`inline-flex shrink-0 items-center justify-center bg-white shadow-sm ring-1 transition-shadow duration-200 ${box} ${
        active ? "ring-emerald-400/70" : "ring-slate-900/10"
      }`}
    >
      <img
        src={src}
        alt={size === "sm" ? "" : `Logo ${name}`}
        aria-hidden={size === "sm" ? true : undefined}
        draggable={false}
        className="h-full w-full object-contain"
      />
    </span>
  );
}
