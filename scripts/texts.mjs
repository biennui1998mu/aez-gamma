// The words of the app, as they stand in the code: what a translation has to cover.
import { readdirSync, readFileSync } from "node:fs";
import { parseSync } from "vite";

export const VIETNAMESE = /[àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ]|\b(?:xong|thay|xem|theo|cho|trong|chung)\b/i;
const files = (dir, end, options) => readdirSync(dir, options).map((f) => f.replaceAll("\\", "/")).filter((f) => f.endsWith(end) && !/\.test\.|^mock\./.test(f)).map((f) => `${dir}/${f}`);

/** Every text literal of a Rust file outside its tests, with `{}` and `{name}` as `{0}`, `{1}`... */
export function rustTexts(code) {
  const found = [];
  const end = code.indexOf("#[cfg(test)]\nmod tests");
  const pattern = /\/\/[^\n]*|'(?:\\.|[^\\'])'|b?r(#*)"([\s\S]*?)"\1|b?"((?:\\[\s\S]|[^"\\])*)"/g;
  for (const m of (end < 0 ? code : code.slice(0, end)).matchAll(pattern)) {
    const plain = m[3]?.replace(/\\(\n\s*|.)/g, (_, c) => (c[0] === "\n" ? "" : c === "n" ? "\n" : c === "t" ? "\t" : c)) ?? m[2];
    if (plain === undefined || !VIETNAMESE.test(plain)) continue;
    let n = 0;
    found.push(plain.replace(/\{\{|\}\}|\{[^{}]*\}/g, (hole) => (hole === "{{" ? "{" : hole === "}}" ? "}" : `{${n++}}`)));
  }
  return found;
}

/** Every node below this one, with those it stands in. */
function* walk(node, above = []) {
  if (Array.isArray(node)) for (const one of node) yield* walk(one, above);
  else if (node && typeof node === "object") {
    if (typeof node.type === "string") yield [node, above];
    const next = typeof node.type === "string" ? [...above, node] : above;
    for (const [key, value] of Object.entries(node)) if (value && typeof value === "object" && key !== "loc") yield* walk(value, next);
  }
}

const isT = (node) => node?.type === "TaggedTemplateExpression" && node.tag.name === "t";

/** `marked`: the texts marked with `t`. `bare`: those somebody forgot to mark. `early`: those read before a language was chosen. */
export function pageTexts(path, code) {
  const marked = [], bare = [], early = [];
  for (const [node, above] of walk(parseSync(path, code).program.body)) {
    if (isT(node)) {
      const text = node.quasi.quasis.map((q, i) => (i ? `{${i - 1}}` : "") + q.value.cooked).join("");
      marked.push(text);
      if (!above.some((a) => /Function/.test(a.type))) early.push(text);
    }
    const text = node.type === "Literal" ? node.value : node.type === "JSXText" ? node.value : node.type === "TemplateElement" && !isT(above.at(-2)) ? node.value.cooked : "";
    if (typeof text === "string" && VIETNAMESE.test(text)) bare.push(text.trim());
  }
  return { marked, bare, early };
}

export const rustFiles = () => ["crates/core/src", "src-tauri/src"].flatMap((dir) => files(dir, ".rs", { recursive: true }));
export const pageFiles = () => [...files("src", ".tsx"), ...files("src", ".ts")];
export const read = (path) => readFileSync(path, "utf8").replaceAll("\r\n", "\n");
