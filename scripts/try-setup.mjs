// Installs the app on a clean Windows and looks whether it opens. Only for GitHub's machines.
//   node scripts/try-setup.mjs <setup.exe> <version> [--to <version> [--from <folder>]]
// With --to it also takes the update the app offers, for real, and waits for that version to open.
// --from: the update lies in that folder and is not on GitHub yet.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { basename, join } from "node:path";

if (!process.env.CI) throw new Error("Chỉ chạy trên máy của GitHub: nó cài và gỡ app thật.");
const [setup, version, , to, , from] = process.argv.slice(2);
const exe = join(process.env.LOCALAPPDATA, "Anh Em Zone Launcher", "aez-launcher.exe");
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const PORT = 9333;
// The usual environment variable is ignored there, because everything runs as administrator.
execFileSync("reg", ["add", "HKLM\\SOFTWARE\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments", "/v", "aez-launcher.exe", "/d", `--remote-debugging-port=${PORT}`, "/f"], { stdio: "ignore" });
mkdirSync("anh", { recursive: true });
if (from) {
  const server = createServer((asked, answer) => {
    const file = join(from, basename(asked.url));
    if (existsSync(file)) answer.end(readFileSync(file));
    else { answer.statusCode = 404; answer.end(); }
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  process.env.AEZ_RELEASES = `http://127.0.0.1:${server.address().port}`;
}

/** What the machine shows when the window does not answer. */
function tellAll() {
  const script = `
    $ErrorActionPreference = 'Continue'
    "quyen quan tri: " + ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(544)
    Get-CimInstance Win32_Process | Where-Object { $_.Name -match 'aez|webview2|setup|WerFault' } | ForEach-Object { "$($_.ProcessId) < $($_.ParentProcessId) $($_.Name) $($_.CommandLine)" }
    Get-Process | Where-Object MainWindowTitle | ForEach-Object { "cua so: $($_.ProcessName) | $($_.MainWindowTitle) | tra loi: $($_.Responding)" }
    Get-ItemProperty 'HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' | ForEach-Object { "WebView2 $($_.pv)" }
    Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Level = 2; StartTime = (Get-Date).AddMinutes(-5) } -MaxEvents 5 | ForEach-Object { $_.Message }
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $b = [Windows.Forms.SystemInformation]::VirtualScreen
    $i = New-Object Drawing.Bitmap $b.Width, $b.Height
    [Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
    $i.Save("$pwd\\anh\\man-hinh.png")`;
  try { console.log(execFileSync("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8" })); } catch (e) { console.log(String(e.stdout ?? e)); }
}
async function look(ms = 60_000) {
  const end = Date.now() + ms;
  let page;
  while (!page) {
    if (Date.now() > end) { tellAll(); throw new Error("App không mở được cửa sổ."); }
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
  /** The page this was opened for is gone, even when another one answers at the same port by now. */
  let gone = false;
  ws.onclose = () => (gone = true);
  const shot = async (name) => writeFileSync(`anh/${name}.png`, Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64"));
  // Versions before 0.6.0 said "Chọn thư mục GAMMA để bắt đầu".
  await until("document.querySelector('.hero h1')?.textContent.includes('GAMMA')");
  // On a small screen the button must not end up below the edge.
  const low = await run("(() => { const b = document.querySelector('.hero .main').getBoundingClientRect(); return b.bottom + screenY + (outerHeight - innerHeight) - screen.availHeight; })()");
  if (low > 0) throw new Error(`Nút chính nằm dưới mép màn hình ${low} px.`);
  return { run, until, shot, gone: () => gone, version: await run("window.__TAURI_INTERNALS__.invoke('refresh').then((s) => s.app)") };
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
    await wait(500);
    if (app.gone()) break;
    // Says what the app shows meanwhile. No answer: the page is closing.
    if (i % 10 === 0) console.log(`${i / 2} giây:`, await Promise.race([app.run("(document.querySelector('dialog[open]') ?? document.body).innerText.replace(/\\s+/g, ' ').slice(0, 300)"), wait(2000)]));
    if (i > 360) {
      await app.shot("khong-dong");
      throw new Error("App không tự đóng để cài.");
    }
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
// A PC with nothing on it: the app has to say what is missing and where it would put it. Nothing is started.
await app.run("[...document.querySelectorAll('[role=tab]')].find((b) => b.textContent.startsWith('Cài từ đầu')).click()");
await app.until("document.querySelectorAll('.step').length === 5");
console.log(await app.run("document.querySelector('.steps').innerText"));
await wait(1000);
await app.shot("cai-tu-dau");
await end();
process.exit(0);
