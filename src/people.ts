import type { People, Player } from "./types";
import { t } from "./lang";

export interface PersonRow {
  name: string;
  /** Null for somebody who may push but never did. */
  player: Player | null;
  /** What GitHub lets them do. Null when this account may not know. */
  right: string | null;
}

/** Everybody with a list, the newest first, then those who could put one up. */
export function peopleRows({ players, writers }: People): PersonRow[] {
  // GitHub does not tell upper and lower case apart in names.
  const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
  const say = (writer?: { waiting: boolean }) => (!writer ? t`Không còn quyền đẩy` : writer.waiting ? t`Chưa nhận lời mời` : t`Được đẩy list`);
  return [
    ...players.map((player) => ({ name: player.name, player, right: writers && say(writers.find((w) => same(w.name, player.name))) })),
    ...(writers ?? []).filter((w) => !players.some((p) => same(p.name, w.name))).map((w) => ({ name: w.name, player: null, right: say(w) })),
  ];
}
