import { expect, test } from "vitest";
import { partOf, toFetch } from "./Setup";
import type { SetupLook } from "./types";

test("a step of the log lights up its own row", () => {
  // The titles as `setup.rs` and `fresh.rs` write them.
  for (const [title, part] of [
    ["Tải công cụ", "tools"], ["Cài DirectX của Microsoft", "windows"], ["Tải Anomaly 1.5.3", "game"], ["Giải nén Anomaly", "game"],
    ["Kiểm Anomaly đang có", "game"], ["Tải kho của GAMMA", "gamma"], ["Tải mod", "gamma"], ["Lắp vào game", "gamma"], ["Hỏi thử ModDB", null],
  ] as const) expect(partOf(title)).toBe(part);
  expect(partOf(undefined)).toBe(null);
});

test("says how much is still to come", () => {
  const look = { tools: false, game: "wanted", mods: null } as SetupLook;
  expect(toFetch(look)).toBe(46e9);
  expect(toFetch({ ...look, tools: true, game: "archive", mods: [100, 400] })).toBe(27e9);
});
