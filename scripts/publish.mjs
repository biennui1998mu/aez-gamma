// Releases the version in Cargo.toml: signs it and puts it on GitHub, where every installed app finds it.
//   node scripts/publish.mjs [--setup file.exe] [--key file] [--send]
// Without --send it does everything but the release. GitHub Actions runs this on its own when the
// version is new; the key is then in AEZ_APP_KEY.
import { createHash, createPublicKey, verify } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = "biennui1998mu/aez-gamma";
/** Always the same name, so one link always leads to the newest version. */
const FILE = "Anh-Em-Zone-Setup.exe";
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const given = (name, fallback) => { const at = process.argv.indexOf(`--${name}`); return at > 0 ? process.argv[at + 1] : fallback; };
const read = (file) => readFileSync(join(root, file), "utf8");
const version = /^version = "(\d+\.\d+\.\d+)"/m.exec(read("Cargo.toml"))[1];
const section = read("CHANGELOG.md").split(/^## /m).find((s) => s.split(/\r?\n/)[0].trim() === version);
const notes = (section ?? "").split(/\r?\n/).filter((l) => l.startsWith("- ")).map((l) => l.slice(2).trim());
if (!notes.length) throw new Error(`CHANGELOG.md chưa có mục "## ${version}" với các dòng "- ...".`);
const setup = resolve(given("setup", join(root, `target/release/bundle/nsis/Anh Em Zone Launcher_${version}_x64-setup.exe`)));
const key = (process.env.AEZ_APP_KEY ?? readFileSync(given("key", join(process.env.ADE_HOME ?? "E:/ADE", "tools/data/aez-launcher/khoa-ky/aez-app.key")), "utf8")).trim();

const out = join(root, "target/phat-hanh");
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
copyFileSync(setup, join(out, FILE));
const sha256 = createHash("sha256").update(readFileSync(setup)).digest("hex");
const about = join(out, "app.json");
writeFileSync(about, JSON.stringify({ version, file: FILE, sha256, size: statSync(setup).size, notes }, null, 1) + "\n");
execFileSync(process.execPath, [join(root, "node_modules/@tauri-apps/cli/tauri.js"), "signer", "sign", "-p", "", about], {
  stdio: ["ignore", "ignore", "inherit"], env: { ...process.env, TAURI_SIGNING_PRIVATE_KEY: key },
});

// Signed with another key than the one built into the app, nobody's app would ever take it.
const lines = (coded) => Buffer.from(coded, "base64").toString("utf8").split(/\r?\n/);
const known = Buffer.from(lines(/KEY: &str = "([^"]+)"/.exec(read("crates/core/src/app.rs"))[1])[1], "base64");
const made = Buffer.from(lines(readFileSync(`${about}.sig`, "utf8"))[1], "base64");
const half = createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), known.subarray(10)]), format: "der", type: "spki" });
if (!verify(null, createHash("blake2b512").update(readFileSync(about)).digest(), half, made.subarray(10))) throw new Error("Khóa ký không khớp khóa công khai trong app. Chưa phát hành gì.");

console.log(`Bản ${version}, ${statSync(setup).size} byte, sha256 ${sha256}\n${notes.map((n) => `- ${n}`).join("\n")}`);
if (process.argv.includes("--send")) {
  const text = join(out, "ghi-chu.md");
  writeFileSync(text, `${notes.map((n) => `- ${n}`).join("\n")}\n\nTải \`${FILE}\`, chạy, xong. Windows hỏi "Windows protected your PC" thì bấm **More info**, rồi **Run anyway**: bộ cài chưa mua chứng chỉ của Microsoft.\n`);
  const commit = execFileSync("git", ["rev-parse", "HEAD"], { cwd: root, encoding: "utf8" }).trim();
  // The release is a draft until every file is there, so nobody ever sees half of one.
  execFileSync("gh", ["release", "create", `v${version}`, join(out, FILE), about, `${about}.sig`, "-R", REPO, "--target", commit, "--title", `Anh Em Zone Launcher ${version}`, "--notes-file", text, "--latest"], { stdio: "inherit" });
} else console.log("Chưa phát hành. Thêm --send để phát hành.");
