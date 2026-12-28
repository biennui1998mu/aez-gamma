import { afterEach, describe, expect, it } from "vitest";
// @ts-expect-error a plain script, shared with the tools
import { pageFiles, pageTexts, read, rustFiles, rustTexts, VIETNAMESE } from "../scripts/texts.mjs";
import { fill, say, sayLine, setLang, t } from "./lang";
import { CORE, PAGE } from "./lang/en";

const pages = (pageFiles() as string[]).map((path) => ({ path, ...(pageTexts(path, read(path)) as { marked: string[]; bare: string[]; early: string[] }) }));
const rust: string[] = [...new Set((rustFiles() as string[]).flatMap((path) => rustTexts(read(path)) as string[]))];
const holes = (text: string) => [...new Set([...text.matchAll(/\{(\d+)/g)].map((m) => m[1]))].sort();

/** Words of the page that are not for reading, or the same in every language. */
const KEPT = ["công cụ", "Tiếng Việt", "Sơn"];
/** What the Rust side writes into files and into the repo. */
const WRITTEN = /^(# |sync\(|\.aez\/)/;
/** First halves of steps in the undo history; the name of the mod or the player follows. */
const joined = (text: string) => `${text} {0}` in CORE;

afterEach(() => setLang("vi"));

describe("the English translation", () => {
  it("covers every text of the page", () => {
    expect(pages.flatMap((p) => p.marked).filter((text) => !(text in PAGE))).toEqual([]);
    expect(Object.keys(PAGE).filter((text) => !pages.some((p) => p.marked.includes(text)))).toEqual([]);
  });
  it("covers every text of the Rust side", () => {
    expect(rust.filter((text) => !(text in CORE) && !joined(text) && !WRITTEN.test(text))).toEqual([]);
    const own = (key: string) => rust.includes(key) || rust.includes(key.replace(/( nhóm)? \{0\}( mod| \(\{1\} mod\))?$/, ""));
    expect(Object.keys(CORE).filter((key) => !own(key))).toEqual([]);
  });
  it("keeps every value and leaves no Vietnamese behind", () => {
    for (const [key, text] of [...Object.entries(PAGE), ...Object.entries(CORE)]) {
      expect(holes(text), key).toEqual(holes(key));
      if (key !== "Ngôn ngữ (Language)") expect(VIETNAMESE.test(text), text).toBe(false);
    }
  });
});

describe("the page", () => {
  it("marks every text, and reads none before the language is known", () => {
    for (const { path, bare, early } of pages.filter((p) => !p.path.startsWith("src/lang/"))) {
      expect(bare.filter((text) => !KEPT.includes(text)), path).toEqual([]);
      expect(early, path).toEqual([]);
    }
  });
});

describe("t and say", () => {
  it("speak Vietnamese until told otherwise", () => {
    expect(t`Thêm ${3} mod`).toBe("Thêm 3 mod");
    expect(say("Gỡ 3 mod")).toBe("Gỡ 3 mod");
  });
  it("fill in values and count", () => {
    setLang("en");
    expect([t`Thêm ${1} mod`, t`Thêm ${3} mod`]).toEqual(["Add 1 mod", "Add 3 mods"]);
    expect([1, 0, 2].map((n) => fill("{0} {0|is|are} {0|one|}", [n]))).toEqual(["1 is one", "0 are ", "2 are "]);
    expect([t`${1} mod khớp`, t`${2} mod khớp`]).toEqual(["1 match", "2 matches"]);
    // A name is not a number, and a value is never read as a pattern.
    expect(say("Bật Big mod")).toBe("Turn on Big mod");
    expect(t`Đã gỡ ${"{0} $& \\"}.`).toBe("Removed {0} $& \\.");
  });
  it("find what the Rust side put together", () => {
    setLang("en");
    expect(say("Gỡ 3 mod")).toBe("Remove 3 mods");
    expect(say("Chuyển nhóm Vũ khí")).toBe("Move the group Vũ khí");
    expect(say("Cập nhật GAMMA lên bản 17/12/2026 (91ad391)")).toBe("Update GAMMA to 17/12/2026 (91ad391)");
    expect(say("Lấy list kèm xrRazom của an-em-hai")).toBe("Get an-em-hai's list with xrRazom");
    expect(say("Chưa cài được DirectX của Microsoft. Cài tiếp phần khác, cuối cùng app nhắc lại.")).toBe("Could not install Microsoft's DirectX. Going on with the rest; the app reminds you at the end.");
    expect(say("File này chứa lối tắt trỏ đi nơi khác, nên app không mở.")).toMatch(/^This file contains links/);
    expect(say("Chưa lấy được xrRazom: tác giả đã gỡ bản 1.6 khỏi trang của họ.")).toBe("Could not get xrRazom: the author took version 1.6 off their page.");
  });
  it("leave names alone, even those that are words of the app", () => {
    setLang("en");
    expect(say("Thêm nhóm Mod mới")).toBe("Add group Mod mới");
    expect(say("Bật Thay súng AK")).toBe("Turn on Thay súng AK");
    expect(say("Chuyển nhóm Vũ khí (5 mod)")).toBe("Move the group Vũ khí (5 mods)");
    expect(t`Thêm ${"1,234"} mod`).toBe("Add 1,234 mods");
  });
  it("find an error inside a line of the log", () => {
    setLang("en");
    expect(sayLine("12- Súng: mới - A: Không tạo được thư mục mods. (os error 5)")).toBe("12- Súng: mới - A: Could not make the mods folder. (os error 5)");
    expect(sayLine("Không tạo được thư mục mods. (os error 5)")).toBe("Could not make the mods folder. (os error 5)");
    expect(sayLine("290- Snow - B: Trang ModDB của Snow không đưa file ra.")).toBe("290- Snow - B: The ModDB page of Snow does not give out the file.");
    expect(sayLine("fatal: unable to access (x)")).toBe("fatal: unable to access (x)");
  });
  it("leave alone what they do not know", () => {
    setLang("en");
    for (const text of ["", "Receiving objects: 40% (113/2260), 9.70 MiB", "Vũ khí", "error: 404"]) expect(say(text)).toBe(text);
  });
  it("change at once", () => {
    setLang("en");
    expect(say("Đã dừng.")).toBe("Stopped.");
    setLang("vi");
    expect(say("Đã dừng.")).toBe("Đã dừng.");
  });
});

it("the setup window names its steps by words the Rust side really uses", () => {
  expect(rust).toContain("Tải công cụ");
});
