/** Numbers, times and names as people read them. */
import { place, t } from "./lang";

export function size(bytes: number): string {
  if (bytes >= 1e9) return `${(bytes / 1e9).toLocaleString(place(), { maximumFractionDigits: 1 })} GB`;
  if (bytes > 0 && bytes < 1e6) return t`dưới 1 MB`;
  return `${Math.round(bytes / 1e6).toLocaleString(place())} MB`;
}

export function ago(seconds: number, now = Date.now() / 1000): string {
  const past = now - seconds;
  if (past < 60) return t`vừa xong`;
  if (past < 3600) return t`${Math.floor(past / 60)} phút trước`;
  if (past < 86400) return t`${Math.floor(past / 3600)} giờ trước`;
  if (past < 7 * 86400) return t`${Math.floor(past / 86400)} ngày trước`;
  return new Date(seconds * 1000).toLocaleDateString(place(), { day: "2-digit", month: "2-digit", year: "numeric" });
}

/** "17/12/2026 (91ad391)" or an old version number, as part of a sentence. */
export function gammaName(state: string): string {
  if (!state) return "GAMMA";
  return state.includes("/") ? t`GAMMA ngày ${state}` : t`GAMMA bản ${state}`;
}

/** A mod's name without the number G.A.M.M.A. puts in front. */
export function bare(name: string): string {
  return name.replace(/^\d+- /, "").replace(/_separator$/, "");
}

/** Where a mod's page lies, by the name people know. */
export function siteOf(page: string | null): "GitHub" | "ModDB" | "web" | null {
  if (!page) return null;
  const host = page.split("/")[2]?.toLowerCase().replace(/^www\./, "");
  return host === "github.com" ? "GitHub" : host === "moddb.com" ? "ModDB" : "web";
}
