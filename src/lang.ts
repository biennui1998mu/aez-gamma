/** The languages of the app. Vietnamese is the original: its words stand in the code and are what a translation is looked up by. */
import { useSyncExternalStore } from "react";
import { CORE, PAGE } from "./lang/en";

export type Lang = "vi" | "en";
export const LANGS: [Lang, string][] = [["vi", "Tiếng Việt"], ["en", "English"]];
type Book = Readonly<Record<string, string>>;
const BOOKS: Partial<Record<Lang, { page: Book; core: Book }>> = { en: { page: PAGE, core: CORE } };
/** How numbers and dates are written. Both put the day first, as G.A.M.M.A.'s own dates in the app do. */
const PLACES: Record<Lang, string> = { vi: "vi", en: "en-GB" };

const KEY = "language";
function read(): Lang {
  try {
    const saved = localStorage.getItem(KEY);
    return LANGS.some(([lang]) => lang === saved) ? (saved as Lang) : "vi";
  } catch {
    return "vi";
  }
}

let now = read();
const watching = new Set<() => void>();
const mark = () => { if (typeof document !== "undefined") document.documentElement.lang = now; };
mark();

export const place = () => PLACES[now];

export function setLang(lang: Lang) {
  now = lang;
  try {
    localStorage.setItem(KEY, lang);
  } catch { /* It holds until the app is closed. */ }
  mark();
  watching.forEach((tell) => tell());
}

/** Whoever uses this is drawn again, with all inside it, when the language changes. */
export function useLang(): Lang {
  return useSyncExternalStore((tell) => { watching.add(tell); return () => void watching.delete(tell); }, () => now);
}

type Value = string | number | null | undefined;
/** Puts the values into `{0}`, and picks between `{0|one|many}`. `{0|s}` is short for `{0||s}`. */
export function fill(text: string, values: readonly Value[]): string {
  return text.replace(/\{(\d+)(?:\|([^{}|]*))?(?:\|([^{}|]*))?\}/g, (_, at: string, one?: string, many?: string) => {
    const value = values[Number(at)] ?? "";
    if (one === undefined) return String(value);
    // Counts may come written out, as "1,234".
    const count = Number(String(value).replace(/[.,]/g, ""));
    // A name in the place of a number, as in "Turn on Big mod", stands for one.
    const single = count === 1 || Number.isNaN(count);
    return many === undefined ? (single ? "" : one) : single ? one : many;
  });
}

/** Marks a text of the page: t`Thêm ${n} mod` is looked up as "Thêm {0} mod". */
export function t(parts: TemplateStringsArray, ...values: Value[]): string {
  const key = parts.reduce((all, part, i) => `${all}{${i - 1}}${part}`);
  return fill(BOOKS[now]?.page[key] ?? key, values);
}

interface Pattern { test: RegExp; text: string }
const patterns = new Map<Lang, Pattern[]>();
const said = new Map<string, string>();
let saidIn = now;
const MOST = 4000;

/** Those with the most words of their own come first: "Tải mod của {0}" before "Tải {0}". */
function patternsOf(lang: Lang, book: Book): Pattern[] {
  let list = patterns.get(lang);
  if (!list) {
    const own = (key: string) => key.replace(/\{\d+\}/g, "").length;
    list = Object.keys(book).filter((key) => /\{\d+\}/.test(key)).sort((a, b) => own(b) - own(a)).map((key) => ({
      test: new RegExp(`^${key.split(/\{\d+\}/).map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("([\\s\\S]*?)")}$`),
      text: book[key]!,
    }));
    patterns.set(lang, list);
  }
  return list;
}

/** Translates what the Rust side says, which is always Vietnamese. What it does not know stays as it is: names, and the words of other programs. */
export function say(text: string): string {
  const book = BOOKS[now]?.core;
  if (!book || !text) return text;
  if (saidIn !== now || said.size > MOST) said.clear();
  saidIn = now;
  let answer = said.get(text);
  if (answer === undefined) {
    answer = book[text] ?? "";
    if (!answer) for (const { test, text: pattern } of patternsOf(now, book)) {
      const found = test.exec(text);
      if (!found) continue;
      answer = fill(pattern.replaceAll("!}", "}"), found.slice(1).map((value, i) => (pattern.includes(`{${i}!}`) ? sayLine(value) : value)));
      break;
    }
    said.set(text, answer ||= text);
  }
  return answer;
}

/** The same for an error as the Rust side writes it into the log: "the mod: what went wrong (the detail)". */
export function sayLine(text: string): string {
  const whole = say(text);
  if (whole !== text || !BOOKS[now]) return whole;
  const starts = [0, ...[...text.matchAll(/: /g)].map((m) => m.index + 2)].slice(0, 8);
  const open = text.endsWith(")") ? text.indexOf(" (") : -1;
  for (const end of open < 0 ? [text.length] : [text.length, open]) for (const start of starts) {
    const part = text.slice(start, end), told = say(part);
    if (told !== part) return text.slice(0, start) + told + (end < text.length ? ` (${say(text.slice(end + 2, -1))})` : "");
  }
  return text;
}
