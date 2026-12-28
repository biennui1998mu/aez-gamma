import { describe, expect, it } from "vitest";
import { ago, bare, gammaName, siteOf, size } from "./words";

describe("words", () => {
  it("says how long ago", () => {
    const now = 1_800_000_000;
    expect(ago(now + 30, now)).toBe("vừa xong");
    expect(ago(now - 59, now)).toBe("vừa xong");
    expect(ago(now - 3599, now)).toBe("59 phút trước");
    expect(ago(now - 7200, now)).toBe("2 giờ trước");
    expect(ago(now - 6 * 86400, now)).toBe("6 ngày trước");
    expect(ago(now - 30 * 86400, now)).toMatch(/2026|2027/);
  });
  it("names the installed G.A.M.M.A.", () => {
    expect(gammaName("17/12/2026 (91ad391)")).toBe("GAMMA ngày 17/12/2026 (91ad391)");
    expect(gammaName("920")).toBe("GAMMA bản 920");
    expect(gammaName("")).toBe("GAMMA");
  });
  it("names the site of a page", () => {
    expect(["https://www.moddb.com/mods/x", "https://github.com/a/b", "https://github.com.evil.example/a", null].map(siteOf)).toEqual(["ModDB", "GitHub", "web", null]);
  });
  it("shortens names and sizes", () => {
    expect(bare("497- Better Tooltips - verdatim")).toBe("Better Tooltips - verdatim");
    expect(bare("Mods of Mod_separator")).toBe("Mods of Mod");
    expect(size(13_800_000_000)).toBe("13,8 GB");
    expect(size(1)).toBe("dưới 1 MB");
    expect(size(0)).toBe("0 MB");
  });
});
