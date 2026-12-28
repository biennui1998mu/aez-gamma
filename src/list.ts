/** What the mod list shows and where a drag lands. No drawing here, so it can be tested. */
import type { Line } from "./types";

export type Row =
  | { kind: "group"; line: Line; total: number; on: number; open: boolean }
  | { kind: "mod"; line: Line };

export type Show = "all" | "mine" | "off" | "trouble";

export const MOD_HEIGHT = 22;
export const GROUP_HEIGHT = 26;

/** Lets people type without accents: "sung" finds "Súng". */
export function plain(text: string): string {
  return text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/đ/g, "d").replace(/Đ/g, "D").toLowerCase();
}

/** A mod without a number did not come from the G.A.M.M.A. list. */
export function isMine(line: Line): boolean {
  return line.kind === "mod" && line.number === null;
}

export function groupsOf(lines: Line[]): { head: Line | null; mods: Line[] }[] {
  const groups: { head: Line | null; mods: Line[] }[] = [{ head: null, mods: [] }];
  for (const line of lines) {
    if (line.kind === "separator") groups.push({ head: line, mods: [] });
    else groups[groups.length - 1]!.mods.push(line);
  }
  return groups[0]!.mods.length ? groups : groups.slice(1);
}

/** One upright mark of the strip. */
export interface Mark {
  look: "bad" | "mine" | "on" | "off";
  line?: Line;
}

export function marksOf(lines: Line[], trouble: ReadonlySet<string>): Mark[][] {
  const look = (line: Line) => (trouble.has(line.name) ? "bad" : !line.on ? "off" : isMine(line) ? "mine" : "on");
  return groupsOf(lines).map((g) => g.mods.map((line) => ({ look: look(line), line }) as Mark));
}

/** The same for a list from the shared repository, which comes as letters. */
export function marksOfText(text: string): Mark[][] {
  const looks: Record<string, Mark["look"]> = { m: "mine", g: "on", ".": "off" };
  return text.split("|").map((group) => [...group].map((letter) => ({ look: looks[letter] ?? "off" })));
}

export function rowsOf(lines: Line[], closed: ReadonlySet<string>, search: string, show: Show, trouble: ReadonlySet<string>): Row[] {
  const words = plain(search).split(/\s+/).filter(Boolean);
  const narrowed = words.length > 0 || show !== "all";
  const fits = (line: Line) => {
    if (show === "mine" && !isMine(line)) return false;
    if (show === "off" && line.on) return false;
    if (show === "trouble" && !trouble.has(line.name)) return false;
    const text = plain(line.name);
    return words.every((word) => text.includes(word));
  };
  const rows: Row[] = [];
  for (const { head, mods } of groupsOf(lines)) {
    const seen = narrowed ? mods.filter(fits) : mods;
    if (head) {
      if (narrowed && seen.length === 0) continue;
      const open = narrowed || !closed.has(head.name);
      rows.push({ kind: "group", line: head, total: mods.length, on: mods.filter((m) => m.on).length, open });
      if (!open) continue;
    }
    for (const line of seen) rows.push({ kind: "mod", line });
  }
  return rows;
}

/** The lines a drag takes along: a group takes its mods, a selected mod takes the selection. */
export function carried(lines: Line[], row: Row, selected: ReadonlySet<string>): string[] {
  if (row.kind === "group") {
    const group = groupsOf(lines).find((g) => g.head?.name === row.line.name);
    return [row.line.name, ...(group?.mods ?? []).map((m) => m.name)];
  }
  if (!selected.has(row.line.name)) return [row.line.name];
  return lines.filter((l) => l.kind !== "separator" && selected.has(l.name)).map((l) => l.name);
}

/** The gap a drag may land in, given the gap under the pointer. Groups only fit between groups. */
export function landing(rows: Row[], gap: number, group: boolean): number {
  if (!group) return Math.max(0, Math.min(gap, rows.length));
  for (let i = Math.max(0, gap); i < rows.length; i++) if (rows[i]!.kind === "group") return i;
  return rows.length;
}

/** The line the drop goes above; `null` is the end of the list. */
export function dropBefore(rows: Row[], gap: number): string | null {
  return rows[gap]?.line.name ?? null;
}

/** The group a mod is in. */
export function groupOf(lines: Line[], name: string): string | null {
  const at = lines.findIndex((l) => l.name === name);
  return lines.slice(0, Math.max(0, at)).findLast((l) => l.kind === "separator")?.name ?? null;
}

/** The line that follows a group: what goes above it is the last of that group. */
export function endOfGroup(lines: Line[], group: string): string | null {
  const at = lines.findIndex((l) => l.name === group);
  return lines.slice(at + 1).find((l) => l.kind === "separator")?.name ?? null;
}

/** Moving with the keyboard: one place up or down among the lines on screen. */
export function stepBefore(lines: Line[], names: string[], direction: -1 | 1): string | null | undefined {
  const moving = new Set(names);
  const at = lines.map((l, i) => (moving.has(l.name) ? i : -1)).filter((i) => i >= 0);
  if (!at.length) return undefined;
  if (direction < 0) return at[0]! > 0 ? lines[at[0]! - 1]!.name : undefined;
  const after = at[at.length - 1]! + 1;
  return after < lines.length ? (lines[after + 1]?.name ?? null) : undefined;
}

export function offsetsOf(rows: Row[]): number[] {
  const offsets = [0];
  for (const row of rows) offsets.push(offsets[offsets.length - 1]! + (row.kind === "group" ? GROUP_HEIGHT : MOD_HEIGHT));
  return offsets;
}

/** The row at a height, by halving. */
export function rowAt(offsets: number[], y: number): number {
  let low = 0;
  let high = offsets.length - 1;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (offsets[middle + 1]! <= y) low = middle + 1;
    else high = middle;
  }
  return low;
}

/** The gap nearest to a height: above a row's middle is the gap before it. */
export function gapAt(offsets: number[], y: number): number {
  const count = offsets.length - 1;
  const row = Math.min(rowAt(offsets, Math.max(0, y)), count);
  if (row >= count) return count;
  return y > (offsets[row]! + offsets[row + 1]!) / 2 ? row + 1 : row;
}
