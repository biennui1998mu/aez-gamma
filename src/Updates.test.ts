import { describe, expect, it } from "vitest";
import type { News, Updates, XrrazomPreview } from "./types";
import { firstChoice, newsOf } from "./Updates";

const nothing: News = { gamma: false, xrrazom: { here: "1.6", ownBuild: false, new: null }, app: null, launcher: null };
const xrrazom: XrrazomPreview = { version: "1.6", day: "2026-12-26", old: "1.5", ownBuild: false, unsure: false, off: false, fresh: false, files: 1, modName: "x", bytes: 1, edited: [], over: [] };
const none: Updates = { gamma: null, xrrazom: null, app: null, launcher: null, troubles: [] };

describe("newer versions", () => {
  it("names the one thing that is newer, and only that", () => {
    expect(newsOf(null)).toBeNull();
    expect(newsOf(nothing)).toBeNull();
    expect(newsOf({ ...nothing, gamma: null, xrrazom: null })).toBeNull();
    expect(newsOf({ ...nothing, gamma: true })).toBe("Cập nhật GAMMA");
    expect(newsOf({ ...nothing, app: "0.5.0" })).toBe("Cập nhật app");
    expect(newsOf({ ...nothing, gamma: true, xrrazom: { here: "1.5", ownBuild: false, new: "1.6" } })).toBe("Cập nhật");
    // Nothing this app can do about that one.
    expect(newsOf({ ...nothing, launcher: { here: "8.6", new: "8.7" } })).toBeNull();
  });
  it("leaves alone what the player does not have or built himself", () => {
    expect(firstChoice({ ...none, xrrazom })).toEqual({ gamma: false, xrrazom: true, app: false });
    expect(firstChoice({ ...none, xrrazom: { ...xrrazom, fresh: true } }).xrrazom).toBe(false);
    expect(firstChoice({ ...none, xrrazom: { ...xrrazom, ownBuild: true } }).xrrazom).toBe(false);
    expect(firstChoice({ ...none, xrrazom: { ...xrrazom, unsure: true } }).xrrazom).toBe(false);
  });
});
