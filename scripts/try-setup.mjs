// Installs the app on a clean Windows and looks whether it opens. Only for GitHub's machines.
//   node scripts/try-setup.mjs <setup.exe> <version> [--to <version>]
// With --to it also takes the update the app offers, for real, and waits for that version to open.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

if (!process.env.CI) throw new Error("Chỉ chạy trên máy của GitHub: nó cài và gỡ app thật.");
const [setup, version, , to] = process.argv.slice(2);
const exe = join(process.env.LOCALAPPDATA, "Anh Em Zone Launcher", "aez-launcher.exe");
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const PORT = 9333;
// The installer hands this on to the app it opens.
process.env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = `--remote-debugging-port=${PORT}`;
mkdirSync("anh", { recursive: true });

async function look(ms = 90_000) {
  const end = Date.now() + ms;
  let page;
  while (!page) {
    if (Date.now() > end) throw new Error("App không mở được cửa sổ.");
    await wait(300);
    try { page = (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).find((p) => p.type === "page" && p.url.includes("tauri")); } catch { /* not yet */ }
  }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => (ws.onopen = r));
  let id = 0;
  const open = new Map();
  ws.onmessage = (m) => { const d = JSON.parse(m.data); open.get(d.id)?.(d.result); open.delete(d.id); };
  const send = (method, params = {}) => new Promise((r) => { open.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  const run = async (code) => (await send("Runtime.evaluate", { expression: code, returnByValue: true, awaitPromise: true })).result.value;
  const until = async (code) => { for (; !(await run(`!!(${code})`)); await wait(200)) if (Date.now() > end) throw new Error(`Không thấy: ${code}\n${await run("document.body.innerText")}`); };
  const shot = async (name) => writeFileSync(`anh/${name}.png`, Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64"));
  await until("document.querySelector('.hero h1')?.textContent.includes('Chọn thư mục GAMMA')");
  return { run, until, shot, version: await run("window.__TAURI_INTERNALS__.invoke('refresh').then((s) => s.app)") };
}
const end = async () => { try { execFileSync("taskkill", ["/F", "/IM", "aez-launcher.exe"], { stdio: "ignore" }); } catch { /* closed already */ } await wait(3000); };
const same = (is, should, what) => { if (is !== should) throw new Error(`${what}: ${is}, cần ${should}`); console.log(`${what}: ${is}`); };

execFileSync(setup, ["/S"], { stdio: "inherit" });
if (!existsSync(exe)) throw new Error(`Cài xong mà không có ${exe}`);
spawn(exe, [], { detached: true, stdio: "ignore" }).unref();
let app = await look();
same(app.version, version, "Cài mới, mở được bản");
await wait(1500);
await app.shot("cai-moi");
if (to) {
  await app.until("document.querySelector('dialog h2')?.textContent === 'Có bản app mới'");
  await app.shot("popup");
  await app.run("document.querySelector('dialog .main').click()");
  // The app closes, the installer runs, and the new version opens by itself.
  for (let i = 0; ; i++) {
    if (i > 60) throw new Error("App không tự đóng để cài.");
    await wait(1000);
    try { await fetch(`http://127.0.0.1:${PORT}/json`); } catch { break; }
  }
  app = await look();
  same(app.version, to, "Tự cập nhật, tự mở lại bản");
  await app.shot("sau-cap-nhat");
} else {
  await end();
  execFileSync(setup, ["/P", "/R", "/UPDATE"], { stdio: "inherit" });
  app = await look();
  same(app.version, version, "Cài đè như lúc cập nhật, tự mở lại bản");
}
await end();
process.exit(0);
