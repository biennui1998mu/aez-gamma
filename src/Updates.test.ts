import { describe, expect, it } from "vitest";
import type { News, Updates, XrrazomPreview } from "./types";
import { firstChoice, newsOf, popupOf } from "./Updates";

const nothing: News = { gamma: false, xrrazom: { here: "1.6", ownBuild: false, new: null }, launcher: null, list: null };
const offer = { version: "0.5.1", size: 1, notes: [] };
const xrrazom: XrrazomPreview = { version: "1.6", day: "2026-12-26", old: "1.5", ownBuild: false, unsure: false, off: false, fresh: false, files: 1, modName: "x", bytes: 1, edited: [], over: [] };
const none: Updates = { gamma: null, xrrazom: null, app: null, launcher: null, troubles: [] };

describe("newer versions", () => {
  it("names the one thing that is newer, and only that", () => {
    expect(newsOf(null, null)).toBeNull();
    expect(newsOf(nothing, null)).toBeNull();
    expect(newsOf({ ...nothing, gamma: null, xrrazom: null }, null)).toBeNull();
    expect(newsOf({ ...nothing, gamma: true }, null)).toBe("Cập nhật GAMMA");
    expect(newsOf(nothing, offer)).toBe("Cập nhật app");
    // Before any folder was chosen.
    expect(newsOf(null, offer)).toBe("Cập nhật app");
    expect(newsOf({ ...nothing, gamma: true, xrrazom: { here: "1.5", ownBuild: false, new: "1.6" } }, null)).toBe("Cập nhật");
    // Nothing this app can do about that one.
    expect(newsOf({ ...nothing, launcher: { here: "8.6", new: "8.7" } }, null)).toBeNull();
  });
  it("opens by itself for the app first, then a list, and not again for what was put off", () => {
    const list = { ...nothing, list: { by: "Hai", time: 5 } };
    const none = new Set<string>();
    expect(popupOf(nothing, null, none)).toBeNull();
    expect(popupOf({ ...nothing, gamma: true }, null, none)).toBeNull();
    const app = popupOf(list, offer, none)!;
    expect(app.kind).toBe("app");
    const second = popupOf(list, offer, new Set([app.key]))!;
    expect(second.kind).toBe("list");
    const both = new Set([app.key, second.key]);
    expect(popupOf(list, offer, both)).toBeNull();
    expect(popupOf(list, { ...offer, version: "0.5.2" }, both)?.kind).toBe("app");
    expect(popupOf({ ...nothing, list: { by: "Hai", time: 6 } }, offer, both)?.kind).toBe("list");
  });
  it("leaves alone what the player does not have or built himself", () => {
    expect(firstChoice({ ...none, xrrazom })).toEqual({ gamma: false, xrrazom: true, app: false });
    expect(firstChoice({ ...none, xrrazom: { ...xrrazom, fresh: true } }).xrrazom).toBe(false);
    expect(firstChoice({ ...none, xrrazom: { ...xrrazom, ownBuild: true } }).xrrazom).toBe(false);
    expect(firstChoice({ ...none, xrrazom: { ...xrrazom, unsure: true } }).xrrazom).toBe(false);
  });
});
