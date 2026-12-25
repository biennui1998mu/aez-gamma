/** A made-up installation for working on the window in a browser. Never part of the built app. */
import type { Api, DropEvent } from "./api";
import type { Finding, Line, PackageView, Snapshot } from "./types";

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
  let tellUnpacked: (p: number) => void = () => {};
  const snap = (): Snapshot => ({
    install: query.has("none") ? null : { root: "G:\\GAMMA", gameDir: "G:\\Anomaly", version: "920" },
    lines, undo: past.at(-1)?.label ?? null, redo: future.at(-1)?.label ?? null,
    busy: query.has("mo2") ? "mod_organizer" : null, running, exe: null, exes: ["bin/AnomalyDX11AVX.exe", "bin/AnomalyDX11.exe", "bin/AnomalyDX9.exe"], spacewar: true, recovered: null,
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
    start: () => wait({ snapshot: snap(), recovered: query.has("recovered") ? "Cài Súng mới" : null, problem: null }, 200),
    chooseFolder: () => { query.delete("none"); lines = make(820); return wait(snap()); },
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
    install: async (name, over) => {
      const snapshot = await change(over ? `Thay ${over}` : `Cài ${name}`, (l) => (over ? l : [...l, { name, title: name, author: null, number: null, kind: "mod", on: true, missing: false }]));
      return { snapshot, name: over ?? name, notes: [] };
    },
    play: () => { running = true; return wait(snap()); },
    setPlayOptions: () => wait(snap()),
    showFolder: () => refuse("Không mở được thư mục."),
    oldCopies: () => wait(2_340_000_000),
    deleteOldCopies: () => wait(snap()),
    onDrop: (tell) => { tellDrop = tell; return () => {}; },
    onUnpacked: (tell) => { tellUnpacked = tell; return () => {}; },
    onGame: () => () => {},
  };
}
