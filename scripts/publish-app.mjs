// Puts a new version of the app into the shared repository, signed, for the others' apps to find.
//   node scripts/publish-app.mjs --notes notes.txt [--setup file.exe] [--repo address] [--key file] [--send]
// Without --send it does everything but the push. The key stays on the maker's PC and never goes into Git.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const given = (name, fallback) => { const at = process.argv.indexOf(`--${name}`); return at > 0 ? process.argv[at + 1] : fallback; };
const { version } = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8"));
const wanted = given("version", version);
const setup = resolve(given("setup", join(root, `target/release/bundle/nsis/Anh Em Zone Launcher_${wanted}_x64-setup.exe`)));
const repo = given("repo", "https://github.com/biennui1998mu/gamma-mods.git");
const key = resolve(given("key", join(process.env.ADE_HOME ?? "E:/ADE", "tools/data/aez-launcher/khoa-ky/aez-app.key")));
const notes = readFileSync(given("notes"), "utf8").split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
for (const file of [setup, key]) if (!existsSync(file)) throw new Error(`Không thấy ${file}`);

const work = mkdtempSync(join(tmpdir(), "aez-publish-"));
const clone = join(work, "repo");
const git = (...args) => execFileSync("git", ["-c", "core.autocrlf=false", ...args], { cwd: existsSync(clone) ? clone : work, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] }).trim();
try {
  // Only the folder of the app: the rest is gigabytes of mods.
  git("clone", "-q", "--depth", "1", "--filter=blob:none", "--no-checkout", "-b", "main", repo, "repo");
  git("sparse-checkout", "set", "app");
  git("checkout", "-q", "main");
  const app = join(clone, "app");
  mkdirSync(app, { recursive: true });
  for (const old of readdirSync(app)) rmSync(join(app, old));
  const file = `aez-launcher-${wanted}-setup.exe`;
  copyFileSync(setup, join(app, file));
  const sha256 = createHash("sha256").update(readFileSync(setup)).digest("hex");
  const about = join(app, "app.json");
  writeFileSync(about, JSON.stringify({ version: wanted, file, sha256, size: statSync(setup).size, notes }, null, 1) + "\n");
  // Writes app.json.sig beside it.
  execFileSync(process.execPath, [join(root, "node_modules/@tauri-apps/cli/tauri.js"), "signer", "sign", "-f", key, "-p", "", about], { stdio: ["ignore", "ignore", "inherit"] });
  if (!existsSync(`${about}.sig`)) throw new Error("Chưa ký được.");
  git("add", "-A", "app");
  const changed = git("diff", "--cached", "--name-status");
  if (changed.split("\n").some((l) => l && !l.split("\t").at(-1).startsWith("app/"))) throw new Error("Có file ngoài thư mục app/.");
  // The public address GitHub makes for an account, never a private one.
  const owner = /github\.com\/([^/]+)\//.exec(repo)?.[1];
  const who = owner ? await (await fetch(`https://api.github.com/users/${owner}`)).json() : { login: "aez", id: 0 };
  git("-c", `user.name=${who.login}`, "-c", `user.email=${who.id}+${who.login}@users.noreply.github.com`, "commit", "-qm", `Anh Em Zone Launcher ${wanted}`);
  console.log(`${basename(setup)}, ${statSync(setup).size} byte, sha256 ${sha256}\n${changed}`);
  if (process.argv.includes("--send")) {
    git("push", "-q", "origin", "HEAD:main");
    console.log(`Đã đẩy bản ${wanted} lên ${repo}`);
  } else console.log("Chưa đẩy. Thêm --send để đẩy.");
} finally {
  rmSync(work, { recursive: true, force: true, maxRetries: 5 });
}
