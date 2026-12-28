import { describe, expect, it } from "vitest";
import { carried, dropBefore, endOfGroup, gapAt, groupOf, landing, marksOf, marksOfText, offsetsOf, plain, rowsOf, stepBefore } from "./list";
import type { Line } from "./types";

const mod = (name: string, on = true, number: number | null = 1): Line => ({ name, title: name, author: null, number, kind: "mod", on, missing: false });
const group = (name: string): Line => ({ ...mod(name, false, null), kind: "separator" });
const LINES = [mod("top"), group("G1"), mod("Súng a"), mod("b", false), group("Empty"), group("G2"), mod("c", true, null), mod("d")];
const none = new Set<string>();
const names = (closed = none, search = "", show: "all" | "mine" | "off" | "trouble" = "all", trouble = none) =>
  rowsOf(LINES, closed, search, show, trouble).map((r) => r.line.name);

describe("rows", () => {
  it("keeps loose mods, groups and empty groups", () => {
    expect(names()).toEqual(["top", "G1", "Súng a", "b", "Empty", "G2", "c", "d"]);
    expect(rowsOf(LINES, none, "", "all", none)[1]).toMatchObject({ total: 2, on: 1, open: true });
  });
  it("hides the mods of closed groups, except while searching", () => {
    expect(names(new Set(["G1"]))).toEqual(["top", "G1", "Empty", "G2", "c", "d"]);
    expect(names(new Set(["G1"]), "sung")).toEqual(["G1", "Súng a"]);
  });
  it("filters", () => {
    expect(names(none, "", "mine")).toEqual(["G2", "c"]);
    expect(names(none, "", "off")).toEqual(["G1", "b"]);
    expect(names(none, "", "trouble", new Set(["d"]))).toEqual(["G2", "d"]);
  });
  it("searches without accents", () => expect(plain("Đồ Họa")).toBe("do hoa"));
});

describe("dragging", () => {
  const rows = rowsOf(LINES, new Set(["G1"]), "", "all", none);
  it("takes the selection only when it starts on it", () => {
    const row = rowsOf(LINES, none, "", "all", none);
    expect(carried(LINES, row[7]!, new Set(["d", "Súng a"]))).toEqual(["Súng a", "d"]);
    expect(carried(LINES, row[6]!, new Set(["d"]))).toEqual(["c"]);
  });
  it("takes a closed group's hidden mods along", () => {
    expect(carried(LINES, rows[1]!, none)).toEqual(["G1", "Súng a", "b"]);
  });
  it("lands a group only between groups", () => {
    // top | G1 (closed) | Empty | G2 | c | d
    expect(landing(rows, 0, true)).toBe(1);
    expect(landing(rows, 4, true)).toBe(6);
    expect(landing(rows, 4, false)).toBe(4);
    expect(dropBefore(rows, 6)).toBeNull();
  });
  it("lands under a closed group as its last mod", () => expect(dropBefore(rows, 2)).toBe("Empty"));
  it("finds the group of a mod", () => {
    expect([groupOf(LINES, "top"), groupOf(LINES, "b"), groupOf(LINES, "d"), groupOf(LINES, "gone")]).toEqual([null, "G1", "G2", null]);
  });
  it("finds the end of a group", () => {
    expect([endOfGroup(LINES, "G1"), endOfGroup(LINES, "Empty"), endOfGroup(LINES, "G2")]).toEqual(["Empty", "G2", null]);
  });
  it("finds the gap under the pointer", () => {
    const offsets = offsetsOf(rows); // 0 22 48 74 100 122 144
    expect([-5, 10, 20, 33, 40, 139, 900].map((y) => gapAt(offsets, y))).toEqual([0, 0, 1, 1, 2, 6, 6]);
    expect(gapAt([0], 10)).toBe(0);
  });
  it("steps with the keyboard", () => {
    expect(stepBefore(LINES, ["b"], -1)).toBe("Súng a");
    expect(stepBefore(LINES, ["c"], 1)).toBeNull();
    expect(stepBefore(LINES, ["Súng a"], 1)).toBe("Empty");
    expect(stepBefore(LINES, ["d"], 1)).toBeUndefined();
    expect(stepBefore(LINES, ["top"], -1)).toBeUndefined();
  });
});

describe("strip", () => {
  it("draws a shared list like the own one", () => {
    const own = marksOf(LINES, none).map((g) => g.map((m) => m.look));
    expect(own).toEqual([["on"], ["on", "off"], [], ["mine", "on"]]);
    expect(marksOfText("g|g.||mg").map((g) => g.map((m) => m.look))).toEqual(own);
    expect(marksOfText("")).toEqual([[]]);
  });
  it("shows trouble before anything else", () => {
    expect(marksOf(LINES, new Set(["b"]))[1]![1]!.look).toBe("bad");
  });
});
