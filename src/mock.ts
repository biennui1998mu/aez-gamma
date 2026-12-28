/** A made-up installation for working on the window in a browser. Never part of the built app. */
import type { Api, DropEvent } from "./api";
import type { Extras, Finding, JobEvent, Line, PackageView, People, SetupLook, Snapshot } from "./types";

const GROUPS = ["Nền tảng", "Âm thanh", "Đồ họa và thời tiết", "Hoạt ảnh và mô hình", "Vũ khí", "Giao diện", "Sinh tồn", "Quái vật", "Nhiệm vụ", "Shaders", "Mods of Mod"];
const WORDS = ["Weapon", "Better", "Sound", "Overhaul", "Hud", "Zone", "Night", "Reload", "Textures", "Repair", "Ammo", "Dynamic", "Mutant", "Scopes", "Patch", "Weathers"];
const AUTHORS = ["Grok", "andtheherois", "Ascii1457", "Demonized", "Utjan", "Vintar0", "Jack_Harris"];

function make(count: number): Line[] {
  const lines: Line[] = [];
  let seed = 7;
  const roll = (n: number) => (seed = (seed * 16807) % 2147483647) % n;
  let number = 1;
  GROUPS.forEach((title, g) => {
    lines.push({ name: `${title}_separator`, title, author: null, number: null, kind: "separator", on: false, missing: false });
    const mine = g === GROUPS.length - 1;
    for (let i = 0; i < (mine ? 34 : Math.round(count / 10)); i++) {
      const title = `${WORDS[roll(16)]} ${WORDS[roll(16)]} ${WORDS[roll(16)]}${roll(9) === 0 ? " with a name that goes on for longer than any window is wide, because authors do that" : ""} ${lines.length}`;
      const author = mine ? null : AUTHORS[roll(7)]!;
      const id = mine ? null : number++;
      lines.push({ name: id ? `${id}- ${title} - ${author}` : title, title, author, number: id, kind: "mod", on: roll(5) !== 0, missing: false });
    }
  });
  return lines;
}

export function mock(): Api {
  const query = new URLSearchParams(location.search);
  const wait = <T,>(value: T, ms = 60) => new Promise<T>((done) => setTimeout(() => done(structuredClone(value)), ms));
  const refuse = (message: string) => Promise.reject({ message, detail: "mock" });
  let lines = query.has("none") ? [] : make(820);
  const past: { lines: Line[]; label: string }[] = [];
  const future: { lines: Line[]; label: string }[] = [];
  let running = false;
  let tellDrop: (e: DropEvent) => void = () => {};
  let gamma = "12/09/2026 (3d3ca7d)";
  let xrrazom = "1.5-dev.60a226129d";
  let repo = "biennui1998mu/gamma-mods";
  let along: Extras | null = query.has("asked") ? { xrrazom: true, mcm: true, saves: false } : null;
  let take: Extras | null = null;
  const offer = query.has("newapp") ? { version: "0.5.1", size: 2_200_000, notes: ["Sửa lỗi lấy list bị dừng khi tên mod có dấu cách ở cuối", "Mở app nhanh hơn"] } : null;
  let stopped = false;
  let tellJob: (e: JobEvent) => void = () => {};
  const now = Date.now() / 1000;
  const marks = (from: Line[]) => from.map((l) => (l.kind === "separator" ? "|" : !l.on ? "." : l.number ? "g" : "m")).join("");
  const people: People = { me: query.has("signedout") ? null : "biennui1998mu", mayPush: query.has("signedout") ? null : !query.has("uninvited") && !query.has("invited"), invited: query.has("invited"),
    writers: ["signedout", "uninvited", "invited"].some((q) => query.has(q)) ? null
      : [{ name: "biennui1998mu", waiting: false }, { name: "An-Em-Hai", waiting: false }, { name: "chua-day-gi", waiting: false }, { name: "ban-moi", waiting: true }], players: query.has("nobody") ? [] : [
    { name: "biennui1998mu", time: now - 7300, gamma, on: 612, own: 35, bytes: 13_800_000_000, marks: marks(make(820)), xrrazom: "1.5-dev.60a226129d", mcm: true, saves: 0 },
    { name: "an-em-hai", time: now - 400, gamma: "17/12/2026 (91ad391)", on: 588, own: 12, bytes: 2_100_000_000, marks: marks(make(760).map((l, i) => ({ ...l, on: l.on && i % 7 !== 0 }))), xrrazom: "1.6", mcm: true, saves: 2 },
    { name: "mot-nguoi-co-ten-dai-lam-luon-do", time: now - 9 * 86400, gamma: "", on: 40, own: 0, bytes: 0, marks: marks(make(40)), xrrazom: null, mcm: false, saves: 0 },
  ] };
  /** Plays a log at the pace of the real thing. */
  const play = async (title: string, lines: [tone: "command" | "output" | "good" | "bad", text: string][], meters = 20) => {
    stopped = false;
    for (const [tone, text] of lines) {
      tellJob({ kind: "log", tone, text, again: false });
      await wait(0, 120);
      if (tone !== "command") continue;
      for (let i = 1; i <= meters; i++) {
        if (stopped) throw { message: "Đã dừng.", detail: "" };
        tellJob({ kind: "step", title, done: i, total: meters });
        tellJob({ kind: "log", tone: "output", text: `Receiving objects: ${Math.round((i / meters) * 100)}% (${i * 113}/${meters * 113}), ${(i * 9.7).toFixed(1)} MiB | 11.20 MiB/s`, again: i > 1 });
        await wait(0, query.has("slow") ? 900 : 60);
      }
    }
  };
  const look: SetupLook = {
    root: "D:\\STALKER\\GAMMA", gameDir: "D:\\STALKER\\Anomaly", archive: null, begun: query.has("half"), windows: query.has("half") ? [] : ["direct_x"],
    tools: query.has("half"), game: query.has("half") ? "here" : "wanted", mods: query.has("half") ? [212, 483] : null, free: 861e9, need: query.has("half") ? 71e9 : 150e9,
    problem: query.has("small") ? { message: "Ổ D: thiếu 30 GB. Dọn bớt, hoặc chọn chỗ khác.", detail: "" } : null,
  };
  let tellUnpacked: (p: number) => void = () => {};
  const snap = (): Snapshot => ({
    unfinished: query.has("none") && look.begun,
    install: query.has("none") ? null : { root: "G:\\GAMMA", gameDir: "G:\\Anomaly", version: "920", gamma, xrrazom },
    app: "0.5.0", lines, undo: past.at(-1)?.label ?? null, redo: future.at(-1)?.label ?? null,
    busy: query.has("mo2") ? "mod_organizer" : null, running, exe: null, exes: ["bin/AnomalyDX11AVX.exe", "bin/AnomalyDX11.exe", "bin/AnomalyDX9.exe"], spacewar: true, recovered: null, repo, along, take,
  });
  const change = (label: string, edit: (l: Line[]) => Line[]) => {
    past.push({ lines, label });
    future.length = 0;
    lines = edit(lines);
    return wait(snap());
  };
  const troubles = (): Finding[] => query.has("trouble")
    ? lines.filter((l) => l.number && [190, 290, 461].includes(l.number)).map((l) => ({ name: l.name, title: l.title, trouble: "empty", expected: null }))
    : [];
  let pack: PackageView | null = null;
  const packs: Record<string, () => PackageView> = {
    simple: () => ({ id: 1, name: "Súng mới", file: "Súng mới.zip", parts: [{ path: "", files: 12, picked: true }], questions: null, older: [], broken: [], notes: [] }),
    parts: () => ({ id: 2, name: "HD Textures", file: "HD.7z", parts: [{ path: "", files: 1200, picked: true }, { path: "Optional/4K cho máy mạnh", files: 300, picked: false }], questions: null, older: [lines.at(-1)!.name], broken: [], notes: [] }),
    ask: () => ({
      id: 3, name: "SoulCrystal", file: "SoulCrystal.7z", parts: null, older: [], broken: troubles().map((t) => t.name), notes: [],
      questions: { name: "SoulCrystal", image: null, steps: [
        { index: 0, name: "Chính", groups: [
          { name: "Kiểu chơi", kind: "exactly_one", choices: ["Dễ", "Thường", "Khó"].map((name, i) => ({ name, description: `Mức ${name.toLowerCase()}. Tác giả khuyên dùng khi mới chơi lần đầu.`, image: null, kind: "optional", picked: i === 1 })) },
          { name: "Thêm", kind: "any", choices: [{ name: "Icon mới", description: "", image: null, kind: "recommended", picked: true }, { name: "Bản cho màn hình rộng", description: "", image: null, kind: "not_usable", picked: false }] },
        ] },
        { index: 1, name: "Vá", groups: [{ name: "Bản vá", kind: "all", choices: [{ name: "Vá cho GAMMA", description: "Luôn cần.", image: null, kind: "required", picked: true }] }] },
      ] },
    }),
  };
  Object.assign(window, { drop: (event: DropEvent) => tellDrop(event) });
  return {
    start: () => query.has("hang") ? new Promise(() => {}) : query.has("nostart") ? refuse("App gặp lỗi khi làm việc này.") : wait({ snapshot: snap(), recovered: query.has("recovered") ? "Cài Súng mới" : null, problem: null }, 200),
    chooseFolder: () => { query.delete("none"); lines = make(820); return wait(snap()); },
    setupLook: () => wait(look, 200),
    setupPlace: () => { look.problem = null; look.root = "E:\\Game\\GAMMA"; return wait(look); },
    setupAnomaly: (from, path) => {
      if (path === "bad") return refuse("Thư mục này không có Anomaly. Chọn thư mục có file AnomalyLauncher.exe.");
      look.game = from === "net" ? "wanted" : from === "file" ? "archive" : "here";
      look.archive = from === "file" ? "C:\\Users\\An\\Downloads\\Anomaly-1.5.3-Full.2.7z" : null;
      return wait(look);
    },
    setupPage: () => refuse("Không mở được trình duyệt."),
    setupRun: async () => {
      look.begun = true;
      await play("Tải công cụ", [["command", "curl -L https://github.com/ModOrganizer2/modorganizer/releases/download/v2.5.2/Mod.Organizer-2.5.2.7z"]], 6);
      look.tools = true;
      if (query.has("dirty")) throw { message: "Anomaly ở D:\\STALKER\\Anomaly có 214 file mod riêng, trộn với GAMMA sẽ lỗi. App chưa đụng gì vào đó. Ở hàng Anomaly, bấm Tải bản sạch.", detail: "gamedata/scripts/mine.script" };
      await play("Tải Anomaly 1.5.3", [["command", "mở https://www.moddb.com/downloads/start/277404"]]);
      look.game = "here"; look.mods = [0, 483];
      await play("Tải mod", [["command", "mở https://www.moddb.com/addons/start/222467"], ["output", "2- Dark Signal Weather Audio - Shrike (2/483)"], ["command", "7z x Dark_Signal.zip"], ["good", "Đã cài xong."]]);
      query.delete("none");
      lines = make(820);
      return { snapshot: snap(), left: query.has("left") ? [{ name: "290- Better Snow - Jack_Harris", why: "Trang mod báo không còn file." }] : [], windows: query.has("left") ? ["direct_x"] : [] };
    },
    chooseArchives: () => wait([`${query.get("pack") ?? "simple"}`]),
    refresh: () => wait(snap()),
    setOn: (names, on) => change(on ? "Bật mod" : "Tắt mod", (l) => l.map((x) => (names.includes(x.name) && x.kind === "mod" ? { ...x, on } : x))),
    move: (names, before) => change("Chuyển mod", (l) => {
      const at = before === null ? -1 : l.findIndex((x) => x.name === before);
      const goal = at < 0 ? undefined : l.slice(at).find((x) => !names.includes(x.name))?.name;
      const rest = l.filter((x) => !names.includes(x.name));
      rest.splice(goal ? rest.findIndex((x) => x.name === goal) : rest.length, 0, ...l.filter((x) => names.includes(x.name)));
      return rest;
    }),
    addGroup: (title, before) => change(`Thêm nhóm ${title}`, (l) => {
      const next = [...l];
      const at = before ? l.findIndex((x) => x.name === before) : l.length;
      next.splice(at, 0, { name: `${title}_separator`, title, author: null, number: null, kind: "separator", on: false, missing: false });
      return next;
    }),
    rename: (name, title) => change("Đổi tên", (l) => l.map((x) => (x.name === name ? { ...x, title, name: x.kind === "separator" ? `${title}_separator` : title } : x))),
    remove: (names) => change("Gỡ mod", (l) => l.filter((x) => !names.includes(x.name))),
    undo: () => { const last = past.pop()!; future.push({ lines, label: last.label }); lines = last.lines; return wait(snap()); },
    redo: () => { const last = future.pop()!; past.push({ lines, label: last.label }); lines = last.lines; return wait(snap()); },
    check: () => wait(troubles(), 150),
    conflicts: () => wait({ total: 214, wins: lines.slice(3, 9).filter((l) => l.kind === "mod").map((l, i) => ({ name: l.name, files: ["gamedata/configs/items/weapons/w_ak74.ltx", "gamedata/scripts/ui_main.script"], count: 40 - i * 5 })), loses: [{ name: lines.at(-1)!.name, files: ["gamedata/configs/mod_system_x.ltx"], count: 1 }] }, 120),
    openPackage: async (path) => {
      for (let p = 0; p <= 100; p += 20) { tellUnpacked(p); await wait(0, 90); }
      if (path === "bad") return refuse("Không thấy phần nào của game trong file này, nên có thể đây không phải mod Anomaly.");
      return wait((pack = (packs[path] ?? packs.simple!)()));
    },
    stopPackage: () => wait(undefined),
    closePackage: () => wait(undefined),
    pickOption: (s, g, c) => {
      const group = pack!.questions!.steps.find((x) => x.index === s)!.groups[g]!;
      group.choices.forEach((x, i) => { x.picked = group.kind === "exactly_one" ? i === c : i === c ? !x.picked : x.picked; });
      return wait(pack!);
    },
    pickPart: (i, on) => { pack!.parts![i]!.picked = on; return wait(pack!); },
    picture: () => wait(null),
    about: (name, net) => {
      const at = lines.findIndex((l) => l.name === name);
      const mine = lines[at]?.number === null;
      const words = "Adds new sights and fixes the old ones.\n\nWorks with BAS and 3DSS. Put it below both, or their files win.\n\nWhat is new in 1.6\n- sharper reticles\n- night colours for every sight\n- no more black border on wide screens\n- the zoom follows the wheel\n- settings in MCM\n- translations by the players of the zone, who also found most of the faults";
      if (net) return wait(mine ? { text: words, pictures: [], page: null, archive: null, same: false } : null, 700);
      return wait({ text: at % 3 ? words : null, pictures: at % 2 ? ["a.png", "b.png", "broken.png"] : [], page: mine ? "https://github.com/a/b" : at % 5 ? "https://www.moddb.com/mods/x" : null, archive: mine && at % 2 ? "C:\\x.zip" : null, same: at % 4 === 1 }, 40);
    },
    modPicture: (_, path) => wait(path.startsWith("broken") ? null
      : `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${path === "a.png" ? 1600 : 500}" height="900"><rect width="100%" height="100%" fill="#5b6b4a"/><circle cx="50%" cy="50%" r="200" fill="#d8ba8c"/></svg>`)}`, 80),
    openModPage: () => refuse("Không mở được trình duyệt."),
    install: async (name, over) => {
      const snapshot = await change(over ? `Thay ${over}` : `Cài ${name}`, (l) => (over ? l : [...l, { name, title: name, author: null, number: null, kind: "mod", on: true, missing: false }]));
      return { snapshot, name: over ?? name, notes: [] };
    },
    play: () => { running = true; return wait(snap()); },
    setPlayOptions: () => wait(snap()),
    showFolder: () => refuse("Không mở được thư mục."),
    oldCopies: () => wait(2_340_000_000),
    deleteOldCopies: () => wait(snap()),
    scene: () => query.has("broken") ? Promise.resolve({ src: {} as string, place: { bad: 1 } as unknown as string }) : wait(query.has("noscene") ? null : { src: `/sandbox/scene${query.get("scene") ?? 0}.jpg`, place: "Cordon" }),
    setRepo: (value) => { repo = value; return wait(snap()); },
    openRepo: () => refuse("Không mở được trình duyệt."),
    people: () => (query.has("offline") ? refuse("Không kết nối được GitHub. Kiểm tra mạng rồi bấm Tải lại.") : wait(people, 500)),
    signIn: async () => { await wait(0, 800); Object.assign(people, { me: "biennui1998mu", mayPush: true, writers: [{ name: "biennui1998mu", waiting: false }] }); },
    push: async (dropGone, chosen) => {
      along = chosen;
      await play("Đẩy mod lên GitHub", [["command", "git push origin main"], ["output", "To https://github.com/biennui1998mu/gamma-mods.git"], ["good", "Đã đồng bộ lên GitHub."]]);
      return { by: "biennui1998mu", mods: 35, files: 5120, bytes: 13_800_000_000, sentFiles: 212, sentBytes: 640_000_000, tooBig: [], same: false, gone: !dropGone && query.has("gone") ? ["Better Snow", "Jaku's Grass"] : [], others: !dropGone && query.has("others") ? ["Cài đặt MCM", "Save player - autosave"] : [], xrrazom: "1.6", mcm: true, saves: 2, notes: query.has("ownexe") ? ["File chạy của xrRazom trên máy này không giống bản phát hành nào của tác giả, nên không ghi vào list."] : [] };
    },
    planList: async (by) => {
      await play("Đọc file mod", [["output", `Đọc list của ${by}`]]);
      return {
        by, time: now - 400, newMods: ["Better Snow", "497- Upgrade Tooltips - verdatim"], changedMods: ["Mods of Mod Patch"], off: lines.slice(2, 14).map((l) => l.name), on: [], order: true,
        downloadFiles: 812, downloadBytes: 1_930_000_000, missing: ["498- Smart Melee Targeting - Jack_Harris"], differs: ["12- Weapon Patch - Grok"], tooBig: [],
        gammaHere: gamma, gammaThere: "17/12/2026 (91ad391)",
        xrrazom: query.has("noauthor") ? null : { version: "1.6", old: "1.5-dev.60a226129d", files: 38, bytes: 227_210_273 }, mcm: true, saves: ["mr bean - autosave", `player - autosave - ${by}`], savesBytes: 3_500_000,
        notes: query.has("noauthor") ? ["Chưa lấy được xrRazom: Không tải được trang. Kiểm tra mạng rồi thử lại."] : [], nothing: query.has("same"),
      };
    },
    takeList: async (chosen) => {
      take = chosen; await play("Tải mod của anh em", [["command", "git fetch origin (212 file)"], ["good", "Đã lắp xong list."]]); return { snapshot: await change("Lấy list của an-em-hai", (l) => l), undoable: true }; },
    checkUpdates: () => wait({
      gamma: query.has("uptodate") || query.has("onlyxr") ? false : gamma.startsWith("12"), launcher: { here: "8.6", new: null },
      xrrazom: { here: xrrazom, ownBuild: false, new: query.has("uptodate") || xrrazom === "1.6" ? null : "1.6" },
      list: query.has("newlist") ? { by: "an-em-hai", time: now - 400 } : null,
    }, 300),
    checkApp: () => (query.has("offline") ? refuse("Không lấy được dữ liệu từ mạng.") : wait(offer, 200)),
    updateApp: async (alone) => {
      console.info("update alone", alone);
      await play("Tải bản mới", [["command", "curl -L https://github.com/biennui1998mu/aez-gamma/releases"]]);
      if (query.has("noinstaller")) throw { message: "Không mở được bộ cài. Phần mềm diệt virus có thể đã chặn.", detail: "os error 225" };
    },
    planUpdates: async () => {
      await play("Đọc bản mới", [["command", "git fetch origin main"], ["output", "Xem bản xrRazom mới nhất trên trang của tác giả"]]);
      const none = query.has("uptodate");
      return {
        gamma: none || query.has("onlyxr") || query.has("trouble") || !gamma.startsWith("12") ? null : { reach: query.has("blocked") ? "closed" as const : "open" as const, preview: {
          from: gamma, to: "17/12/2026 (91ad391)", news: ["Fixed SSS conflicts", "Added Better Upgrade Tooltips by verdatim", "Added GAMMA Mags Reloaded"],
          newMods: ["497- Better Upgrade Tooltips - verdatim", "498- Smart Melee Targeting - Jack_Harris"], changedMods: ["190- Screen Space Shaders 24 - Ascii1457"], mended: [],
          files: 240, fromModdb: 5, fromElsewhere: 3, atHand: 0, kept: ["G:/Anomaly/bin/AnomalyDX11AVX.exe"], replaced: [], nothing: false,
        } },
        xrrazom: none || xrrazom === "1.6" ? null : {
          version: "1.6", day: "2026-12-26", old: query.has("fresh") ? null : xrrazom, ownBuild: false, unsure: query.has("unsure"), off: query.has("coopoff"), fresh: query.has("fresh"), files: 38, modName: "xrRazom Co-op", bytes: 227_210_273,
          edited: query.has("edited") ? ["gamedata/scripts/xrr_ui.script"] : [], over: query.has("edited") ? [{ name: "Anh Em Zone Fixpack", files: ["gamedata/scripts/xrr_money.script", "gamedata/configs/ui/xrr.xml"] }] : [],
        },
        app: offer,
        launcher: { here: "8.6", new: query.has("newlauncher") ? "8.7" : null },
        troubles: query.has("trouble") ? [{ what: "gamma" as const, error: { message: "Không tải được trang. Kiểm tra mạng rồi thử lại.", detail: "curl: (6) Could not resolve host" } }] : [],
      };
    },
    update: async (wanted) => {
      await play("Tải bản mới", [["command", "mở https://www.moddb.com/addons/start/304678"], ["command", "curl -L https://github.com/a/b/archive/main.zip"], ["good", "Đã cập nhật xong."]]);
      const failed = query.has("halfway") ? { what: "xrrazom" as const, error: { message: "Mạng bị ngắt giữa chừng.", detail: "curl: (56)" } } : null;
      if (wanted.gamma) gamma = "17/12/2026 (91ad391)";
      if (wanted.xrrazom && !failed) xrrazom = "1.6";
      const done = (["gamma", "xrrazom", "app"] as const).filter((what) => wanted[what] && what !== failed?.what);
      return { snapshot: await change("Cập nhật xrRazom lên 1.6", (l) => l), done, failed, left: query.has("left") ? [{ name: "498- Smart Melee Targeting - Jack_Harris", why: "ModDB ngắt giữa chừng." }] : [] };
    },
    openLauncherPage: () => refuse("Không mở được trình duyệt."),
    stopJob: () => { stopped = true; return wait(undefined); },
    onJob: (tell) => { tellJob = tell; return () => {}; },
    onDrop: (tell) => { tellDrop = tell; return () => {}; },
    onUnpacked: (tell) => { tellUnpacked = tell; return () => {}; },
    onGame: () => () => {},
  };
}
