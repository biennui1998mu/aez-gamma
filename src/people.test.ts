import { describe, expect, it } from "vitest";
import { peopleRows } from "./people";
import type { People, Player } from "./types";

const player = (name: string): Player => ({ name, time: 0, gamma: "", on: 0, own: 0, bytes: 0, marks: "", xrrazom: null, mcm: false, saves: 0 });
const people = (names: string[], writers: People["writers"]): People => ({ me: null, mayPush: null, invited: false, players: names.map(player), writers });
const said = (p: People) => peopleRows(p).map((r) => `${r.name}: ${r.player ? "list" : "trống"}, ${r.right}`);

describe("people", () => {
  it("says who may push, with or without a list", () => {
    expect(said(people(["an", "cu"], [{ name: "chu", waiting: false }, { name: "An", waiting: false }, { name: "moi", waiting: true }]))).toEqual([
      "an: list, Được đẩy list",
      "cu: list, Không còn quyền đẩy",
      "chu: trống, Được đẩy list",
      "moi: trống, Chưa nhận lời mời",
    ]);
  });
  it("says nothing about rights it may not know", () => {
    expect(said(people(["an"], null))).toEqual(["an: list, null"]);
  });
});
