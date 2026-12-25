import { FolderPlus, PackagePlus, Redo2, Search, Settings as Gear, Undo2, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { asProblem, type Api } from "./api";
import { Details } from "./Details";
import { Dialog } from "./Dialog";
import { Install } from "./Install";
import { rowsOf, stepBefore, type Show } from "./list";
import { ModList, type ListHandle } from "./ModList";
import { Settings } from "./Settings";
import { Strip } from "./Strip";
import type { Finding, Line, PackageView, Problem, Snapshot } from "./types";

type Note = { id: number; text: string; undo?: boolean; bad?: boolean; detail?: string };
type Ask =
  | { kind: "settings" }
  | { kind: "trouble"; list: Finding[] }
  | { kind: "name"; line: Line | null; before: string | null }
  | { kind: "install"; view: PackageView; problem?: Problem }
  | { kind: "unpack"; file: string };

const NOTE_TIME = 6000;
const FILTERS: [Show, string][] = [["all", "Tất cả"], ["mine", "Mod tự thêm"], ["off", "Đang tắt"], ["trouble", "Có vấn đề"]];
const EMPTY: ReadonlySet<string> = new Set();
const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

/** Shows a message above everything, an open dialog included. */
const onTop = (element: HTMLDivElement | null) => element?.showPopover();

/** Whether the archive leaves nothing to ask, so dropping it is all it takes. */
export function isPlain(view: PackageView): boolean {
  return !view.questions && !view.older.length && !view.broken.length && !view.notes.length && view.parts?.length === 1 && view.parts[0]!.picked;
}

function readClosed(): Set<string> {
  try {
    return new Set(JSON.parse(localStorage.getItem("closed") ?? "[]") as string[]);
  } catch {
    return new Set();
  }
}

export function App({ api }: { api: Api }) {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [tab, setTab] = useState<"play" | "mods">("play");
  const [findings, setFindings] = useState<Finding[] | null>(null);
  const [note, setNote] = useState<Note | null>(null);
  const [ask, setAsk] = useState<Ask | null>(null);
  const [percent, setPercent] = useState<number | null>(null);
  const [dropping, setDropping] = useState(false);
  const [closed, setClosed] = useState(readClosed);
  const [search, setSearch] = useState("");
  const [show, setShow] = useState<Show>("all");
  const [selected, setSelected] = useState<ReadonlySet<string>>(EMPTY);
  const [anchor, setAnchor] = useState<string | null>(null);
  const [fresh, setFresh] = useState<ReadonlySet<string>>(EMPTY);
  const [goal, setGoal] = useState<string | null>(null);
  const list = useRef<ListHandle>(null);
  const searchBox = useRef<HTMLInputElement>(null);
  const queue = useRef<string[]>([]);
  const installing = useRef(false);
  const stopped = useRef(false);
  const noteId = useRef(0);

  const tell = useCallback((next: Omit<Note, "id">) => setNote({ ...next, id: ++noteId.current }), []);
  const fail = useCallback((error: unknown) => {
    const problem = asProblem(error);
    tell({ text: problem.message, detail: problem.detail, bad: true });
  }, [tell]);

  useEffect(() => {
    if (!note || note.bad) return;
    const timer = setTimeout(() => setNote(null), NOTE_TIME);
    return () => clearTimeout(timer);
  }, [note]);

  // ---------------------------------------------------------------- reading

  useEffect(() => {
    api.start().then(({ snapshot, recovered, problem }) => {
      setSnap(snapshot);
      if (problem) tell({ text: problem.message, detail: problem.detail, bad: true });
      else if (recovered) tell({ text: `Lần trước app bị tắt giữa chừng khi "${recovered}". Mọi thứ đã được trả về như cũ.` });
    }, fail);
  }, [api, fail, tell]);

  const recovered = snap?.recovered;
  useEffect(() => {
    if (recovered) tell({ text: `Lần trước app bị tắt giữa chừng khi "${recovered}". Mọi thứ đã được trả về như cũ.` });
  }, [recovered, tell]);

  const lines = useMemo(() => snap?.lines ?? [], [snap]);
  const installed = !!snap?.install;
  // The check reads the mod folders, so it runs again whenever the list may have changed.
  useEffect(() => {
    if (!installed) return;
    let stale = false;
    api.check().then((found) => !stale && setFindings(found), () => {});
    return () => void (stale = true);
  }, [api, installed, lines]);

  const running = !!snap && (snap.running || snap.busy === "game");
  const waiting = !!snap?.busy || !!snap?.running;
  useEffect(() => {
    if (!installed) return;
    const look = () => {
      if (document.visibilityState === "visible") api.refresh().then(setSnap, fail);
    };
    window.addEventListener("focus", look);
    // Only while another program is in the way: nothing announces that it has closed.
    const timer = waiting ? setInterval(look, 2000) : undefined;
    return () => {
      window.removeEventListener("focus", look);
      clearInterval(timer);
    };
  }, [api, installed, waiting, fail]);

  useEffect(() => api.onGame((event) => {
    if (event.kind === "failed") fail(event.error);
    if (event.kind === "closed" && event.code !== 0) tell({ text: "Game vừa đóng bất thường. Nhật ký nằm ở Anomaly\\appdata\\logs.", detail: `mã thoát ${event.code}`, bad: true });
    if (event.kind !== "started") api.refresh().then(setSnap, fail);
  }), [api, fail, tell]);

  // ---------------------------------------------------------------- changing

  const mark = useCallback((names: string[]) => {
    setFresh(new Set(names));
    setTimeout(() => setFresh(EMPTY), 700);
  }, []);
  const apply = useCallback(async (job: Promise<Snapshot>, done?: string, touched?: string[]) => {
    try {
      const next = await job;
      setSnap(next);
      if (touched) mark(touched);
      // An older message goes: its Hoàn tác would now take back this change instead of that one.
      if (done) tell({ text: done, undo: true });
      else setNote(null);
      return true;
    } catch (error) {
      fail(error);
      // The list on screen may be behind the one on disk; show the real one.
      api.refresh().then(setSnap, () => {});
      return false;
    }
  }, [api, fail, mark, tell]);

  const titles = (names: string[]) => (names.length === 1 ? lines.find((l) => l.name === names[0])?.title ?? names[0]! : `${names.length} mod`);
  const toggle = (names: string[], on: boolean) => void apply(api.setOn(names, on));
  const move = (names: string[], before: string | null) => void apply(api.move(names, before), undefined, names);
  const remove = async (names: string[]) => {
    const text = `Đã gỡ ${titles(names)}.`;
    if (await apply(api.remove(names), text)) setSelected(EMPTY);
  };
  const undo = useCallback(() => {
    if (snap?.undo && !waiting) void apply(api.undo()).then((ok) => ok && tell({ text: `Đã hoàn tác: ${snap.undo}.` }));
  }, [api, apply, snap, tell, waiting]);
  const redo = useCallback(() => {
    if (snap?.redo && !waiting) void apply(api.redo()).then((ok) => ok && tell({ text: `Đã làm lại: ${snap.redo}.` }));
  }, [api, apply, snap, tell, waiting]);

  const goTo = useCallback((name: string) => {
    setTab("mods");
    setSearch("");
    setShow("all");
    setClosed((old) => {
      let head: string | null = null;
      for (const line of lines) {
        if (line.kind === "separator") head = line.name;
        if (line.name === name) break;
      }
      if (!head || !old.has(head)) return old;
      const next = new Set(old);
      next.delete(head);
      return next;
    });
    setSelected(new Set([name]));
    setAnchor(name);
    setGoal(name);
  }, [lines]);

  // ---------------------------------------------------------------- installing

  const next = useCallback(async () => {
    const path = queue.current.shift();
    if (!path) {
      installing.current = false;
      return setAsk(null);
    }
    installing.current = true;
    stopped.current = false;
    setPercent(null);
    setAsk({ kind: "unpack", file: fileName(path) });
    try {
      const view = await api.openPackage(path);
      if (stopped.current) {
        await api.closePackage();
        return void next();
      }
      if (!isPlain(view)) return setAsk({ kind: "install", view });
      const done = await api.install(view.name, null).catch((error: unknown) => asProblem(error));
      // For instance a name Windows refuses: the dialog has room to choose another.
      if ("message" in done) return setAsk({ kind: "install", view, problem: done });
      setSnap(done.snapshot);
      mark([done.name]);
      goTo(done.name);
      tell({ text: [`Đã cài ${done.name}. Mod nằm cuối danh sách nên thắng các mod khác.`, ...done.notes].join(" "), undo: true });
    } catch (error) {
      void api.closePackage();
      if (!stopped.current) fail(error);
    }
    void next();
  }, [api, fail, goTo, mark, tell]);

  const add = useCallback((paths: string[]) => {
    if (!paths.length) return;
    queue.current.push(...paths);
    if (!installing.current) {
      setNote(null);
      void next();
    }
  }, [next]);

  const finish = async (name: string, over: string | null): Promise<Problem | null> => {
    try {
      const done = await api.install(name, over);
      setSnap(done.snapshot);
      mark([done.name]);
      goTo(done.name);
      tell({ text: [over ? `Đã thay ${done.name}.` : `Đã cài ${done.name}.`, ...done.notes].join(" "), undo: true });
      void next();
      return null;
    } catch (error) {
      return asProblem(error);
    }
  };
  const cancelInstall = () => {
    void api.closePackage();
    void next();
  };

  const canInstall = installed && !waiting;
  useEffect(() => api.onUnpacked(setPercent), [api]);
  useEffect(() => api.onDrop((event) => {
    if (event.kind === "over") setDropping(true);
    else setDropping(false);
    if (event.kind !== "drop") return;
    if (!installed) tell({ text: "Hãy chọn thư mục GAMMA trước, rồi kéo mod vào.", bad: true });
    else if (waiting) tell({ text: "Chưa cài được mod khi game hoặc Mod Organizer đang mở.", bad: true });
    else add(event.paths);
  }), [api, add, installed, tell, waiting]);

  // ---------------------------------------------------------------- playing

  const launch = (settingsWindow: boolean) => {
    setAsk(null);
    void apply(api.play(settingsWindow));
  };
  const play = async () => {
    try {
      const found = await api.check();
      setFindings(found);
      const wrong = found.filter((f) => !f.expected);
      if (wrong.length) setAsk({ kind: "trouble", list: wrong });
      else launch(false);
    } catch (error) {
      fail(error);
    }
  };

  // ---------------------------------------------------------------- the list

  const wrong = useMemo(() => (findings ?? []).filter((f) => !f.expected), [findings]);
  const trouble = useMemo(() => new Set(wrong.map((f) => f.name)), [wrong]);
  const rows = useMemo(() => rowsOf(lines, closed, search, show, trouble), [lines, closed, search, show, trouble]);
  const chosen = useMemo(() => lines.filter((l) => selected.has(l.name)), [lines, selected]);
  const active = useMemo(() => lines.filter((l) => l.kind === "mod" && l.on).length, [lines]);
  const narrowed = search.trim() !== "" || show !== "all";

  useEffect(() => localStorage.setItem("closed", JSON.stringify([...closed])), [closed]);
  useEffect(() => {
    if (!goal) return;
    list.current?.show(goal);
    setGoal(null);
  }, [goal, rows]);

  const onKey = (e: React.KeyboardEvent) => {
    const changes = e.altKey || e.key === " " || e.key === "Delete";
    if (waiting && changes) return e.preventDefault();
    const mods = chosen.filter((l) => l.kind === "mod").map((l) => l.name);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const way = e.key === "ArrowDown" ? 1 : -1;
      if (e.altKey) {
        if (!mods.length || narrowed) return;
        const before = stepBefore(lines, mods, way);
        if (before !== undefined) move(mods, before);
        return;
      }
      const at = rows.findIndex((r) => r.line.name === anchor);
      const to = rows[Math.max(0, Math.min(rows.length - 1, at + way))];
      if (!to) return;
      setSelected(new Set([to.line.name]));
      setAnchor(to.line.name);
      setGoal(to.line.name);
    } else if (e.key === " " && mods.length) {
      e.preventDefault();
      toggle(mods, !chosen.every((l) => l.on || l.kind !== "mod"));
    } else if (e.key === "Delete" && chosen.length) void remove(chosen.map((l) => l.name));
    else if (e.key === "Escape") setSelected(EMPTY);
    else if (e.key === "a" && e.ctrlKey) {
      e.preventDefault();
      setSelected(new Set(rows.filter((r) => r.kind === "mod").map((r) => r.line.name)));
    }
  };
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (!e.ctrlKey || ask) return;
      const typing = e.target instanceof HTMLInputElement;
      if (e.key === "z" && !typing) { e.preventDefault(); undo(); }
      if (e.key === "y" && !typing) { e.preventDefault(); redo(); }
      if (e.key === "f") { e.preventDefault(); setTab("mods"); requestAnimationFrame(() => searchBox.current?.focus()); }
    };
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  }, [ask, undo, redo]);

  const choose = async () => {
    try {
      const picked = await api.chooseFolder();
      if (picked) { setSnap(picked); setNote(null); setSelected(EMPTY); }
    } catch (error) {
      fail(error);
    }
  };

  // ---------------------------------------------------------------- drawing

  if (!snap) return <div className="app"><p className="stranded">Đang đọc danh sách mod</p>{note && <p className="stranded">{note.text}</p>}</div>;

  const status = !installed ? "Chọn thư mục GAMMA để bắt đầu"
    : running ? "Game đang chạy"
    : snap.busy === "mod_organizer" ? "Mod Organizer đang mở"
    : snap.busy === "gamma_launcher" ? "GAMMA Launcher đang mở"
    : wrong.length ? `${wrong.length} mod đang trống`
    : "Sẵn sàng vào Zone";
  const under = !installed ? "Đó là thư mục chứa file ModOrganizer.exe."
    : running ? "Danh sách mod mở khóa lại khi thoát game."
    : snap.busy ? "Đóng chương trình đó để chơi hoặc đổi mod ở đây."
    : wrong.length ? "Game vẫn chạy được, nhưng sẽ thiếu đồ của các mod này."
    : `${active} mod đang bật${findings ? ", không mod nào thiếu" : ""}.`;
  const mainButton = installed
    ? <button className="main" disabled={waiting} onClick={() => void play()}>{running ? "Đang chơi" : "Chơi"}</button>
    : <button className="main" onClick={() => void choose()}>Chọn thư mục</button>;
  const strip = installed && <Strip lines={lines} trouble={trouble} onPick={goTo} />;
  const seeTrouble = wrong.length > 0 && !snap.busy && !running && (
    <button onClick={() => { setTab("mods"); setSearch(""); setShow("trouble"); }}>Xem mod trống</button>
  );

  return (
    <div className="app" data-tab={installed ? tab : "play"} data-drop={dropping || undefined}>
      <nav className="top">
        <strong>Anh Em Zone</strong>
        {installed && (
          <div className="tabs" role="tablist">
            <button role="tab" aria-selected={tab === "play"} onClick={() => setTab("play")}>Chơi</button>
            <button role="tab" aria-selected={tab === "mods"} onClick={() => setTab("mods")}>Mod</button>
          </div>
        )}
        <span className="grow" />
        <button className="icon" disabled={!snap.undo || waiting} aria-label="Hoàn tác" title={snap.undo ? `Hoàn tác: ${snap.undo}` : "Chưa có gì để hoàn tác"} onClick={undo}><Undo2 size={18} /></button>
        <button className="icon" disabled={!snap.redo || waiting} aria-label="Làm lại" title={snap.redo ? `Làm lại: ${snap.redo}` : "Chưa có gì để làm lại"} onClick={redo}><Redo2 size={18} /></button>
        <button className="icon" aria-label="Cài đặt" title="Cài đặt" onClick={() => setAsk({ kind: "settings" })}><Gear size={18} /></button>
      </nav>

      {tab === "mods" && installed ? (
        <main className="mods">
          <div className="tools">
            <label className="search"><Search size={16} />
              <input ref={searchBox} value={search} placeholder="Tìm mod" aria-label="Tìm mod" onChange={(e) => setSearch(e.target.value)} />
              {search && <button className="icon small" aria-label="Xóa ô tìm" title="Xóa ô tìm" onClick={() => setSearch("")}><X size={16} /></button>}
            </label>
            <select aria-label="Lọc" value={show} onChange={(e) => setShow(e.target.value as Show)}>
              {FILTERS.map(([value, text]) => <option key={value} value={value}>{text}</option>)}
            </select>
            <span className="grow" />
            <button disabled={waiting} onClick={() => setAsk({ kind: "name", line: null, before: chosen[0]?.name ?? null })}><FolderPlus size={16} />Thêm nhóm</button>
            <button disabled={!canInstall} onClick={() => api.chooseArchives().then(add, fail)}><PackagePlus size={16} />Cài mod</button>
          </div>
          <div className="split">
            <div className="list-side">
              <ModList ref={list} lines={lines} rows={rows} selected={selected} trouble={trouble} fresh={fresh} anchor={anchor}
                canDrag={!narrowed && !waiting} locked={waiting}
                onSelect={(names, from) => { setSelected(new Set(names)); setAnchor(from); }}
                onToggle={toggle} onMove={move} onKey={onKey}
                onOpen={(group) => setClosed((old) => { const now = new Set(old); if (!now.delete(group)) now.add(group); return now; })} />
              {rows.length === 0 && <p className="nothing">{narrowed ? (show === "trouble" && !search ? "Không mod nào có vấn đề." : "Không có mod nào khớp.") : "Chưa có mod nào. Kéo file mod vào đây để cài."}</p>}
            </div>
            {chosen.length > 0 && (
              <Details api={api} lines={lines} selected={chosen} locked={waiting} finding={chosen.length === 1 ? findings?.find((f) => f.name === chosen[0]!.name) : undefined}
                onClose={() => setSelected(EMPTY)} onPick={goTo} onToggle={toggle} onRemove={(names) => void remove(names)}
                onRename={(line) => setAsk({ kind: "name", line, before: null })} onFolder={(name) => void api.showFolder(name).catch(fail)} />
            )}
          </div>
        </main>
      ) : (
        <main className="home">
          <h1>S.T.A.L.K.E.R. G.A.M.M.A.</h1>
          <p>{installed ? (snap.install!.version ? `Bản ${snap.install!.version}. Kéo file mod vào cửa sổ này để cài thêm.` : "Kéo file mod vào cửa sổ này để cài thêm.") : "Cài mod, sắp xếp mod và chơi, tất cả ở đây."}</p>
        </main>
      )}

      <div className="paint">
        <section className="paint-home" aria-hidden={tab === "mods" && installed} inert={tab === "mods" && installed}>
          <h2>{status}</h2>
          <p>{under}</p>
          {strip}
          <div className="buttons">{mainButton}{seeTrouble}</div>
        </section>
        <section className="paint-bar" aria-hidden={tab === "play" || !installed} inert={tab === "play" || !installed}>
          <div><h2>{status}</h2><p>{under}</p></div>
          {strip}
          {mainButton}
        </section>
        <section className="paint-drop" aria-hidden={!dropping}><h2>Thả ra để cài</h2><p>File zip, 7z, rar, hoặc cả thư mục mod.</p></section>
      </div>

      {note && (
        <div ref={onTop} popover="manual" className={note.bad ? "note bad" : "note"} role={note.bad ? "alert" : "status"} key={note.id}>
          <span>{note.text}{note.detail && <details><summary>Chi tiết</summary>{note.detail}</details>}</span>
          {note.undo && snap.undo && <button onClick={() => { setNote(null); undo(); }}>Hoàn tác</button>}
          <button className="icon small" aria-label="Đóng" title="Đóng" onClick={() => setNote(null)}><X size={16} /></button>
        </div>
      )}

      {ask?.kind === "unpack" && (
        <Dialog title="Đang mở file mod" progress={percent} actions={<button onClick={() => { stopped.current = true; queue.current = []; void api.stopPackage(); }}>Dừng</button>}>
          <p className="path">{ask.file}</p>
          <p className="quiet">{percent === null ? "Đang đọc file" : `Đã giải nén ${percent}%`}</p>
        </Dialog>
      )}
      {ask?.kind === "install" && <Install key={ask.view.id} api={api} start={ask.view} problem={ask.problem} onDone={finish} onCancel={cancelInstall} />}
      {ask?.kind === "settings" && (
        <Settings api={api} snapshot={snap} onClose={() => setAsk(null)} onFolder={() => void choose()}
          onOptions={(exe, spacewar) => void apply(api.setPlayOptions(exe, spacewar))} onGameSettings={() => launch(true)}
          onDeleteCopies={() => void apply(api.deleteOldCopies())} />
      )}
      {ask?.kind === "trouble" && (
        <Dialog title={`${ask.list.length} mod đang trống`} onClose={() => setAsk(null)}
          actions={<><button onClick={() => launch(false)}>Vẫn chơi</button><button className="main" onClick={() => { setAsk(null); setTab("mods"); setSearch(""); setShow("trouble"); }}>Xem mod</button></>}>
          <p>Các mod này đang bật nhưng không có file, thường do tải hụt. Vào game sẽ thiếu đồ hoặc lỗi.</p>
          <ul className="plain">{ask.list.slice(0, 8).map((f) => <li key={f.name}>{f.title}</li>)}{ask.list.length > 8 && <li className="quiet">và {ask.list.length - 8} mod nữa</li>}</ul>
        </Dialog>
      )}
      {ask?.kind === "name" && (
        <NameDialog line={ask.line} onClose={() => setAsk(null)} onDone={async (title) => {
          const { line, before } = ask;
          const ok = await apply(line ? api.rename(line.name, title) : api.addGroup(title, before), line ? `Đã đổi tên thành ${title}.` : `Đã thêm nhóm ${title}.`);
          if (ok) { setAsk(null); setSelected(EMPTY); }
        }} />
      )}
    </div>
  );
}

function NameDialog(props: { line: Line | null; onClose: () => void; onDone: (title: string) => Promise<void> }) {
  const [title, setTitle] = useState(props.line?.title ?? "");
  const group = !props.line || props.line.kind === "separator";
  return (
    <Dialog title={props.line ? "Đổi tên" : "Thêm nhóm"} onClose={props.onClose}
      actions={<><button onClick={props.onClose}>Thôi</button><button className="main" type="submit" form="name" disabled={!title.trim()}>{props.line ? "Đổi tên" : "Thêm"}</button></>}>
      <form id="name" onSubmit={(e) => { e.preventDefault(); void props.onDone(title.trim()); }}>
        <label className="field">{group ? "Tên nhóm" : "Tên mod"}<input data-first value={title} maxLength={100} onChange={(e) => setTitle(e.target.value)} /></label>
      </form>
    </Dialog>
  );
}
