import { ChevronsDownUp, ChevronsUpDown, FolderPlus, PackagePlus, Redo2, Search, Settings as Gear, Undo2, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { AboutApp } from "./AboutApp";
import { useAbout } from "./AboutMod";
import { asProblem, type Api } from "./api";
import { Details, useConflicts } from "./Details";
import { Dialog } from "./Dialog";
import { GroupPicker } from "./GroupPicker";
import { Install } from "./Install";
import { groupOf, groupsOf, isMine, marksOf, rowsOf, stepBefore, type Show } from "./list";
import { Log, useLog } from "./Log";
import { Menu, type MenuItem } from "./Menu";
import { ModList, type ListHandle } from "./ModList";
import { alongText, EVERYTHING } from "./Along";
import { GoneDialog, LeftDialog, PushDialog, TakeDialog } from "./Previews";
import { Settings } from "./Settings";
import { PARTS, partOf, Setup } from "./Setup";
import { Strip } from "./Strip";
import { Sync } from "./Sync";
import type { Extras, Finding, Left, Line, News, Offer, PackageView, People, Problem, Ready, SetupLook, Snapshot, TakePreview, Updates, Wanted } from "./types";
import { AppDialog, ListDialog, newsOf, popupOf, UpdatesDialog } from "./Updates";
import { ago, gammaName, size } from "./words";
import { Zone } from "./Zone";
import { say, t, useLang } from "./lang";

type Note = { id: number; text: string; undo?: boolean; bad?: boolean; detail?: string };
type Ask =
  | { kind: "settings" }
  | { kind: "about" }
  | { kind: "trouble"; list: Finding[] }
  | { kind: "name"; line: Line | null; before: string | null }
  | { kind: "install"; view: PackageView; problem?: Problem }
  | { kind: "unpack"; file: string }
  | { kind: "send"; names: string[] }
  | { kind: "push" }
  | { kind: "gone"; names: string[]; others: string[] }
  | { kind: "take"; preview: TakePreview }
  | { kind: "updates"; updates: Updates }
  | { kind: "app"; offer: Offer }
  | { kind: "list"; list: { by: string; time: number }; key: string }
  | { kind: "ready"; ready: Ready }
  | { kind: "left"; left: Left[] };

type Tab = "play" | "mods" | "sync" | "log" | "setup";
const tabs = (): [Tab, string][] => [["play", t`Chơi`], ["mods", t`Mod`], ["sync", t`Đồng bộ`], ["log", t`Nhật ký`]];
/** Before there is anything to play. */
const firstTabs = (): [Tab, string][] => [["play", t`Bắt đầu`], ["setup", t`Cài từ đầu`]];

/** The long work, while it runs and how it ended. */
interface Work {
  title: string;
  state: "running" | "good" | "bad";
  text: string;
  detail?: string;
  /** It only reads the mods, so the game may run meanwhile. */
  quiet?: boolean;
}

const NOTE_TIME = 6000;
/** Reading the mods takes a second or two. After this long something is wrong. */
const STUCK = 15_000;
/** How often an open app looks for something newer. */
const LOOK_AGAIN = 30 * 60_000;
const filters = (): [Show, string][] => [["all", t`Tất cả`], ["mine", t`Mod tự thêm`], ["off", t`Đang tắt`], ["trouble", t`Có vấn đề`]];
const EMPTY: ReadonlySet<string> = new Set();
const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

/** Shows a message above everything, an open dialog included. */
const onTop = (element: HTMLDivElement | null) => element?.showPopover();

/** Changes the screen with the PDA coming up or going down, where the web view can show it. */
function lift(change: () => void, then?: () => void) {
  if (document.hidden || matchMedia("(prefers-reduced-motion: reduce)").matches || !document.startViewTransition) {
    change();
    if (then) requestAnimationFrame(then);
    return;
  }
  const moving = document.startViewTransition(() => {
    flushSync(change);
    then?.();
  });
  // A second change right behind skips the first; it still happens, only without being shown.
  moving.ready.catch(() => {});
}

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
  const lang = useLang();
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [tab, setTabNow] = useState<Tab>("play");
  /** So far only the first screen was seen, so its entrance may play. */
  const [arriving, setArriving] = useState(true);
  const setTab = useCallback((next: Tab, then?: () => void) => lift(() => {
    setTabNow(next);
    if (next !== "play") setArriving(false);
  }, then), []);
  const [near, setNear] = useState(false);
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
  const [work, setWork] = useState<Work | null>(null);
  const [stopping, setStopping] = useState(false);
  const [look, setLook] = useState<SetupLook | null>(null);
  const [people, setPeople] = useState<People | null>(null);
  const [peopleProblem, setPeopleProblem] = useState<Problem | null>(null);
  const [news, setNews] = useState<News | null>(null);
  const [offer, setOffer] = useState<Offer | null>(null);
  /** Counts the times the app looked for something newer. */
  const [round, setRound] = useState(0);
  /** Popups that were put off. They come back when the app is opened again. */
  const [later, setLater] = useState<ReadonlySet<string>>(EMPTY);
  /** The mods could not be read at all. A newer app may be the cure, so that much still works. */
  const [stuck, setStuck] = useState(false);
  /** From the click on Chơi until the game is there. */
  const [starting, setStarting] = useState(false);
  const [scene, setScene] = useState<{ src: string; place: string | null } | null>(null);
  const log = useLog(api);
  const list = useRef<ListHandle>(null);
  const searchBox = useRef<HTMLInputElement>(null);
  /** `over`: the installed mod this is to replace. */
  const queue = useRef<{ path: string; over?: string; same?: boolean }[]>([]);
  const [menu, setMenu] = useState<{ line: Line; x: number; y: number } | null>(null);
  const closeMenu = useCallback(() => setMenu(null), []);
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
      if (problem) fail(problem);
      else if (recovered) tell({ text: t`Lần trước app bị tắt giữa chừng khi "${say(recovered)}". Mọi thứ đã được trả về như cũ.` });
    }, (error: unknown) => { setStuck(true); fail(error); });
  }, [api, fail, tell]);
  const reading = !snap;
  useEffect(() => {
    if (!reading) return;
    const timer = setTimeout(() => setStuck(true), STUCK);
    return () => clearTimeout(timer);
  }, [reading]);

  const recovered = snap?.recovered;
  useEffect(() => {
    if (recovered) tell({ text: t`Lần trước app bị tắt giữa chừng khi "${say(recovered)}". Mọi thứ đã được trả về như cũ.` });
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
  const working = work?.state === "running";
  /** Another program holds the mods. */
  const taken = !!snap?.busy || !!snap?.running;
  const waiting = taken || working;
  useEffect(() => {
    if (!installed || working) return;
    const look = () => {
      if (document.visibilityState === "visible") api.refresh().then(setSnap, fail);
    };
    window.addEventListener("focus", look);
    // Only while another program is in the way: nothing announces that it has closed.
    const timer = taken ? setInterval(look, 2000) : undefined;
    return () => {
      window.removeEventListener("focus", look);
      clearInterval(timer);
    };
  }, [api, installed, taken, working, fail]);

  useEffect(() => api.onGame((event) => {
    if (event.kind === "failed") fail(event.error);
    if (event.kind === "closed" && event.code !== 0) tell({ text: t`Game vừa đóng bất thường. Nhật ký nằm ở Anomaly\\appdata\\logs.`, detail: t`mã thoát ${event.code}`, bad: true });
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

  const titles = (names: string[]) => (names.length === 1 ? lines.find((l) => l.name === names[0])?.title ?? names[0]! : t`${names.length} mod`);
  const toggle = (names: string[], on: boolean) => void apply(api.setOn(names, on));
  const move = (names: string[], before: string | null) => void apply(api.move(names, before), undefined, names);
  /** For moves out of sight: shows where the mods went, once they are there. */
  const send = async (names: string[], before: string | null, text: string) => {
    if (await apply(api.move(names, before), text, names)) setGoal(names.at(-1)!);
  };
  const remove = async (names: string[]) => {
    const text = t`Đã gỡ ${titles(names)}.`;
    if (await apply(api.remove(names), text)) setSelected(EMPTY);
  };
  const undo = useCallback(() => {
    if (snap?.undo && !waiting) void apply(api.undo()).then((ok) => ok && tell({ text: t`Đã hoàn tác: ${say(snap.undo!)}.` }));
  }, [api, apply, snap, tell, waiting]);
  const redo = useCallback(() => {
    if (snap?.redo && !waiting) void apply(api.redo()).then((ok) => ok && tell({ text: t`Đã làm lại: ${say(snap.redo!)}.` }));
  }, [api, apply, snap, tell, waiting]);

  const goTo = useCallback((name: string) => {
    setTab("mods");
    setSearch("");
    setShow("all");
    setSelected(new Set([name]));
    setAnchor(name);
    setGoal(name);
  }, [setTab]);

  // ---------------------------------------------------------------- installing

  const next = useCallback(async () => {
    const item = queue.current.shift();
    if (!item) {
      installing.current = false;
      return setAsk(null);
    }
    const { path, over, same } = item;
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
      if (over) return setAsk({ kind: "install", view: { ...view, older: [over, ...view.older.filter((name) => name !== over)],
        again: t`Cài lại từ ${fileName(path)}.${same ? "" : t` App không chắc đây đúng là file đã cài lần trước, hãy xem lại tên file trước khi thay.`}` } });
      if (!isPlain(view)) return setAsk({ kind: "install", view });
      const done = await api.install(view.name, null).catch((error: unknown) => asProblem(error));
      // For instance a name Windows refuses: the dialog has room to choose another.
      if ("message" in done) return setAsk({ kind: "install", view, problem: done });
      setSnap(done.snapshot);
      mark([done.name]);
      goTo(done.name);
      tell({ text: [t`Đã cài ${done.name}. Mod nằm cuối danh sách nên thắng các mod khác.`, ...done.notes.map(say)].join(" "), undo: true });
    } catch (error) {
      void api.closePackage();
      if (!stopped.current) fail(error);
    }
    void next();
  }, [api, fail, goTo, mark, tell]);

  const add = useCallback((paths: string[], over?: string, same?: boolean) => {
    if (!paths.length) return;
    queue.current.push(...paths.map((path) => ({ path, over, same })));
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
      tell({ text: [over ? t`Đã thay ${done.name}.` : t`Đã cài ${done.name}.`, ...done.notes.map(say)].join(" "), undo: true });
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
  const onAnomaly = useRef<(from: "file" | "folder" | "net", path: string | null) => void>(() => {});
  useEffect(() => api.onUnpacked(setPercent), [api]);
  useEffect(() => api.onDrop((event) => {
    if (event.kind === "over") setDropping(true);
    else setDropping(false);
    if (event.kind !== "drop") return;
    if (!installed) {
      const path = event.paths[0];
      if (path && !working) onAnomaly.current(/\.\w{2,3}$/.test(path) ? "file" : "folder", path);
    }
    else if (waiting) tell({ text: t`Chưa cài được mod khi game hoặc Mod Organizer đang mở.`, bad: true });
    else add(event.paths);
  }), [api, add, installed, tell, waiting, working]);

  // ---------------------------------------------------------------- playing

  const launch = (settingsWindow: boolean) => {
    setAsk(null);
    setStarting(true);
    void apply(api.play(settingsWindow)).finally(() => setStarting(false));
  };
  const play = async () => {
    setStarting(true);
    try {
      const found = await api.check();
      setFindings(found);
      const wrong = found.filter((f) => !f.expected);
      if (wrong.length) { setAsk({ kind: "trouble", list: wrong }); setStarting(false); }
      else launch(false);
    } catch (error) {
      fail(error);
      setStarting(false);
    }
  };

  // ---------------------------------------------------------------- sharing and updating

  const root = snap?.install?.root;
  const gamma = snap?.install?.gamma;
  const xrrazom = snap?.install?.xrrazom;
  const repo = snap?.repo;
  useEffect(() => {
    if (!root) return;
    let stale = false;
    api.scene().then((view) => !stale && setScene(view), () => {});
    return () => void (stale = true);
  }, [api, root]);
  // Quiet when there is no network: the player came to play, not to update.
  useEffect(() => setNews(null), [root, repo, gamma, xrrazom]);
  useEffect(() => {
    if (!root) return;
    let stale = false;
    api.checkUpdates().then((found) => !stale && setNews(found), () => {});
    return () => void (stale = true);
  }, [api, root, repo, gamma, xrrazom, round]);
  useEffect(() => {
    let stale = false;
    api.checkApp().then((found) => !stale && setOffer(found), () => {});
    return () => void (stale = true);
  }, [api, round]);
  useEffect(() => {
    if (waiting) return;
    const timer = setInterval(() => setRound((n) => n + 1), LOOK_AGAIN);
    return () => clearInterval(timer);
  }, [waiting]);
  // Never in the way of a game, of work, or of another question.
  const popup = popupOf(news, offer, later);
  const quiet = snap ? !waiting && !starting && !ask && !dropping : stuck && !ask;
  useEffect(() => {
    if (!popup || !quiet || installing.current) return;
    if (popup.kind === "app") setAsk({ kind: "app", offer: offer! });
    else setAsk({ kind: "list", list: news!.list!, key: popup.key });
  }, [popup?.key, quiet]);
  const putOff = (key: string) => {
    setLater((old) => new Set(old).add(key));
    setAsk(null);
  };

  const loadPeople = useCallback(async () => {
    setPeopleProblem(null);
    try {
      setPeople(await api.people());
    } catch (error) {
      setPeopleProblem(asProblem(error));
    }
  }, [api]);
  const onSync = tab === "sync";
  useEffect(() => {
    if (onSync && root) void loadPeople();
  }, [onSync, root, repo, loadPeople]);
  // The invitation is accepted in the browser, so the answer may be new when the player comes back.
  const invited = onSync && !!people?.invited;
  useEffect(() => {
    if (!invited) return;
    const again = () => void loadPeople();
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, [invited, loadPeople]);

  /** Runs one long job in the log. Gives nothing back when it failed or was stopped. */
  const run = async <T,>(title: string, job: () => Promise<T>, text: (result: T) => string, quiet = false, place: Tab = "log"): Promise<T | undefined> => {
    log.clearStep();
    setNote(null);
    setStopping(false);
    setWork({ title, state: "running", text: t`Đang chuẩn bị`, quiet });
    setTab(place);
    try {
      const result = await job();
      setWork({ title, state: "good", text: text(result) });
      return result;
    } catch (error) {
      const { message, detail } = asProblem(error);
      setWork({ title, state: "bad", text: message, detail });
      // The mods on disk may have moved on, for example when the last step was refused.
      api.refresh().then(setSnap, () => {});
      return undefined;
    }
  };

  const push = async (along: Extras, dropGone = false) => {
    setAsk(null);
    const done = await run(t`Đồng bộ lên GitHub`, () => api.push(dropGone, along), (done) => done.gone.length + done.others.length
      ? t`Chưa đẩy gì.`
      : done.same
      ? t`GitHub đã có đúng list này, không có gì để đẩy.${done.notes.map((n) => ` ${say(n)}`).join("")}`
      : t`Đã đẩy ${done.mods} mod tự thêm. Lần này gửi ${done.sentFiles} file, ${size(done.sentBytes)}.${done.tooBig.length ? t` ${done.tooBig.length} file quá 100 MB bị bỏ lại.` : ""}${done.notes.map((n) => ` ${say(n)}`).join("")}`, true);
    // The app has it written down; this is the copy on screen.
    if (done) setSnap((now) => now && { ...now, along });
    if (done && done.gone.length + done.others.length) setAsk({ kind: "gone", names: done.gone, others: done.others });
  };
  const signIn = async () => {
    if (!await run(t`Đăng nhập GitHub`, () => api.signIn().then(() => true), () => t`Đã đăng nhập.`)) return;
    setPeople(null);
    setTab("sync");
  };
  const askPush = () => {
    const before = people?.players.some((p) => p.name === people.me);
    if (before && snap?.along) void push(snap.along);
    else setAsk({ kind: "push" });
  };
  const planTake = async (name: string) => {
    const preview = await run(t`Xem list của ${name}`, () => api.planList(name), () => t`Đã xem xong, chưa đổi gì.`);
    if (preview) setAsk({ kind: "take", preview });
  };
  const take = async (preview: TakePreview, along: Extras) => {
    setAsk(null);
    const next = await run(t`Lấy list của ${preview.by}`, () => api.takeList(along), () => t`Danh sách mod giờ giống máy ${preview.by}.`);
    if (!next) return;
    setSnap(next.snapshot);
    setSelected(EMPTY);
    setNews((now) => now && { ...now, list: null });
    setRound((n) => n + 1);
    tell({ text: t`Đã lấy list của ${preview.by}.`, undo: next.undoable });
  };
  const planUpdates = async () => {
    setAsk(null);
    const updates = await run(t`Kiểm tra bản mới`, api.planUpdates, () => t`Đã xem xong, chưa đổi gì.`);
    if (updates) setAsk({ kind: "updates", updates });
  };
  const update = async (updates: Updates, wanted: Wanted) => {
    setAsk(null);
    const names = { gamma: `GAMMA ${updates.gamma?.preview.to}`, xrrazom: `xrRazom ${updates.xrrazom?.version}`, app: `app ${updates.app?.version}` };
    const title = t`Cập nhật`;
    const ended = (text: string, bad: boolean) => { setWork({ title, state: bad ? "bad" : "good", text }); return text; };
    const done = await run(title, () => api.update(wanted), () => "");
    if (!done) return;
    setSnap(done.snapshot);
    if (done.done.includes("app")) return void ended(t`App đang đóng để cài bản mới, rồi tự mở lại.`, false);
    const good = t`Đã lên ${done.done.map((what) => names[what]).join(t` và `)}.`;
    if (done.failed) {
      const missed = done.left.length ? t` Còn ${done.left.length} mod GAMMA chưa tải được.` : "";
      const text = ended(t`${good}${missed} Chưa xong ${names[done.failed.what]}: ${say(done.failed.error.message)}`, true);
      if (done.left.length) setAsk({ kind: "left", left: done.left });
      return tell({ text, detail: say(done.failed.error.detail), bad: true });
    }
    ended(done.left.length ? t`${good} Còn ${done.left.length} mod GAMMA chưa tải được.` : good, false);
    if (done.left.length) setAsk({ kind: "left", left: done.left });
    // Undo takes back one of them at a time, so it is only offered where that is plain.
    else tell({ text: good, undo: done.done.length === 1 });
  };
  const stop = () => {
    setStopping(true);
    void api.stopJob();
  };

  // ---------------------------------------------------------------- from nothing

  // What lies on the disk says how far it is, so it is looked at again when another part begins.
  const part = partOf(log.step?.title);
  const onSetup = tab === "setup" && !installed;
  useEffect(() => {
    if (!onSetup) return;
    let stale = false;
    api.setupLook().then((found) => !stale && setLook(found), fail);
    return () => void (stale = true);
  }, [api, fail, onSetup, part, working]);
  /** A choice for the installation from nothing. What went wrong before may be settled by it. */
  const settle = async (choice: Promise<SetupLook | null>) => {
    try {
      const found = await choice;
      if (!found) return;
      setLook(found);
      setWork(null);
      setNote(null);
    } catch (error) {
      fail(error);
    }
  };
  onAnomaly.current = (from, path) => {
    if (tab !== "setup") setTab("setup");
    void settle(api.setupAnomaly(from, path));
  };
  const setup = async () => {
    const ready = await run(t`Cài từ đầu`, api.setupRun, () => t`Đã cài xong.`, false, "setup");
    if (!ready) return;
    setSnap(ready.snapshot);
    setTab("play");
    setAsk({ kind: "ready", ready });
  };

  // ---------------------------------------------------------------- the list

  const wrong = useMemo(() => (findings ?? []).filter((f) => !f.expected), [findings]);
  const trouble = useMemo(() => new Set(wrong.map((f) => f.name)), [wrong]);
  const rows = useMemo(() => rowsOf(lines, closed, search, show, trouble), [lines, closed, search, show, trouble]);
  const chosen = useMemo(() => lines.filter((l) => selected.has(l.name)), [lines, selected]);
  const active = useMemo(() => {
    const mods = lines.filter((l) => l.kind === "mod");
    return t`${mods.filter((l) => l.on).length}/${mods.length} mod đang bật`;
  }, [lines, lang]);
  const marks = useMemo(() => marksOf(lines, trouble), [lines, trouble]);
  const narrowed = search.trim() !== "" || show !== "all";
  const one = tab === "mods" && chosen.length === 1 ? chosen[0]! : null;
  const known = useConflicts(api, one, lines);
  const about = useAbout(api, one?.kind === "mod" && !one.missing ? one.name : null, lines);
  const clash = useMemo(() => new Map([...(known?.wins ?? []).map((o) => [o.name, true] as const), ...(known?.loses ?? []).map((o) => [o.name, false] as const)]), [known]);
  const groups = useMemo(() => lines.filter((l) => l.kind === "separator").map((l) => l.name), [lines]);
  const anyOpen = groups.some((g) => !closed.has(g));
  const openAll = (open: boolean) => setClosed(open ? new Set() : new Set(groups));

  useEffect(() => localStorage.setItem("closed", JSON.stringify([...closed])), [closed]);
  useEffect(() => {
    if (!goal) return;
    // Its group opens first; the next turn finds the row. A group itself needs no opening.
    const group = lines.some((l) => l.name === goal && l.kind !== "separator") ? groupOf(lines, goal) : null;
    if (group && closed.has(group)) return setClosed((old) => new Set([...old].filter((name) => name !== group)));
    list.current?.show(goal);
    setGoal(null);
  }, [goal, rows, lines, closed]);
  useEffect(() => { if (!chosen.length) setMenu(null); }, [chosen]);

  const openGroup = (group: string) => setClosed((old) => { const now = new Set(old); if (!now.delete(group)) now.add(group); return now; });
  const openFolder = (name: string) => void api.showFolder(name).catch(fail);
  const openPage = (name: string) => void api.openModPage(name).catch(fail);
  const menuOf = (line: Line): MenuItem[][] => {
    // A right click selects its row first, so these are the rows it is about.
    const mods = chosen.filter((l) => l.kind === "mod").map((l) => l.name);
    const single = chosen.length === 1;
    const addGroup: MenuItem = { text: t`Thêm nhóm phía trên`, off: waiting, run: () => setAsk({ kind: "name", line: null, before: chosen[0]?.name ?? line.name }) };
    const rename: MenuItem = { text: t`Đổi tên`, off: waiting, run: () => setAsk({ kind: "name", line, before: null }) };
    if (line.kind === "separator" && single) {
      const inside = groupsOf(lines).find((g) => g.head?.name === line.name)?.mods.filter((l) => l.kind === "mod").map((l) => l.name) ?? [];
      const open = !closed.has(line.name);
      return [
        [{ text: open ? t`Thu gọn` : t`Mở ra`, off: narrowed, run: () => openGroup(line.name) },
          { text: t`Thu gọn hết`, off: narrowed || !anyOpen, run: () => openAll(false) }, { text: t`Mở hết`, off: narrowed || !closed.size, run: () => openAll(true) }],
        [{ text: t`Bật hết mod trong nhóm`, off: waiting || !inside.length, run: () => toggle(inside, true) }, { text: t`Tắt hết mod trong nhóm`, off: waiting || !inside.length, run: () => toggle(inside, false) }],
        [addGroup, rename, { text: t`Bỏ nhóm`, hint: "Delete", off: waiting, run: () => void remove([line.name]) }],
      ];
    }
    const allOn = chosen.every((l) => l.on || l.kind !== "mod");
    return [
      [{ text: allOn ? t`Tắt` : t`Bật`, hint: "Space", off: waiting || !mods.length, run: () => toggle(mods, !allOn) }],
      [{ text: t`Chuyển tới nhóm`, off: waiting || !mods.length || !groups.length, run: () => setAsk({ kind: "send", names: mods }) },
        { text: t`Xuống cuối danh sách`, off: waiting || !mods.length, run: () => void send(mods, null, t`Đã chuyển ${titles(mods)} xuống cuối danh sách.`) }, addGroup],
      single ? [
        { text: t`Mở thư mục`, off: line.missing, run: () => openFolder(line.name) },
        { text: t`Mở trang mod`, off: !about?.page, run: () => openPage(line.name) },
        ...(isMine(line) ? [{ text: t`Cài lại từ file cũ`, off: !canInstall || !about?.archive, run: () => add([about!.archive!], line.name, about!.same) }, rename] : []),
      ] : [],
      [{ text: t`Gỡ`, hint: "Delete", off: waiting || line.kind === "fixed", run: () => void remove(chosen.map((l) => l.name)) }],
    ];
  };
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
      if (e.key === "f") { e.preventDefault(); setTab("mods", () => searchBox.current?.focus()); }
    };
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  }, [ask, undo, redo]);

  const choose = async () => {
    try {
      const picked = await api.chooseFolder();
      if (!picked) return;
      setSnap(picked);
      setNote(null);
      setSelected(EMPTY);
      // Unpacked, but never installed: the other screen finishes it.
      if (!picked.install) setTab("setup");
      else if (tab === "setup") setTab("play");
    } catch (error) {
      fail(error);
    }
  };

  // ---------------------------------------------------------------- drawing

  const appDialog = ask?.kind === "app" && (
    <AppDialog offer={ask.offer} here={snap?.app ?? null} percent={log.step && log.step.total > 0 ? Math.min(100, (log.step.done / log.step.total) * 100) : null}
      onLater={() => putOff(`app ${ask.offer.version}`)} onStop={() => void api.stopJob()}
      onUpdate={() => { log.clearStep(); return api.updateApp(!snap).then(() => null, asProblem); }} />
  );
  if (!snap) return (
    <div className="app">
      <div className="stranded">
        <p>{!stuck ? t`Đang đọc danh sách mod` : note ? note.text : t`Đọc danh sách mod lâu hơn bình thường`}</p>
        {stuck && note?.detail && <details><summary>{t`Chi tiết`}</summary>{note.detail}</details>}
        {stuck && <div className="buttons">
          <button onClick={() => location.reload()}>{t`Thử lại`}</button>
          {offer && <button className="main" onClick={() => setAsk({ kind: "app", offer })}>{t`Cập nhật app`}</button>}
        </div>}
      </div>
      {appDialog}
    </div>
  );

  const status = !installed ? (working ? t`Đang cài` : snap.unfinished ? t`Đang cài dở` : t`Chưa có GAMMA`)
    : running ? t`Game đang chạy`
    : snap.busy === "mod_organizer" ? t`Mod Organizer đang mở`
    : snap.busy === "gamma_launcher" ? t`GAMMA Launcher đang mở`
    : working ? work.title
    : wrong.length ? t`${wrong.length} mod đang trống`
    : t`Sẵn sàng vào Zone`;
  const under = !installed ? (working ? t`Cứ để app mở cho tới khi xong.` : snap.unfinished ? t`Những gì đã tải vẫn còn, app làm nốt phần còn lại.` : t`Chưa có gì thì app tải và cài hết. Đã cài rồi thì chỉ cho app thư mục GAMMA, chơi được ngay.`)
    : running ? t`Danh sách mod mở khóa lại khi thoát game.`
    : snap.busy ? t`Đóng chương trình đó để chơi hoặc đổi mod ở đây.`
    : working ? (work.quiet ? t`Cứ chơi trong lúc này. Đổi mod thì chờ xong.` : t`Chơi và đổi mod được lại khi việc này xong.`)
    : wrong.length ? t`Game vẫn chạy được, nhưng sẽ thiếu đồ của các mod này.`
    : `${active}${findings ? t`, không mod nào thiếu` : ""}.`;
  const mainButton = installed
    ? <button className="main" disabled={taken || (working && !work.quiet)} onClick={() => void play()}
        onPointerEnter={() => setNear(true)} onPointerLeave={() => setNear(false)} onFocus={(e) => setNear(e.currentTarget.matches(":focus-visible"))} onBlur={() => setNear(false)}>{running ? t`Đang chơi` : t`Chơi`}</button>
    : <button className="main" onClick={() => setTab("setup")}>{working ? t`Xem` : snap.unfinished ? t`Cài tiếp` : t`Cài từ đầu`}</button>;
  const strip = installed && <Strip groups={marks} onPick={goTo} />;
  const seeTrouble = wrong.length > 0 && !snap.busy && !running && (
    <button onClick={() => { setTab("mods"); setSearch(""); setShow("trouble"); }}>{t`Xem mod trống`}</button>
  );

  const percent100 = working && log.step && log.step.total > 0 ? Math.min(100, Math.floor((log.step.done / log.step.total) * 100)) : null;
  const mine = people?.players.find((p) => p.name === people.me);
  const bar = tab === "sync" ? {
    title: !people ? t`List của bạn` : !people.me ? t`Bạn chưa đăng nhập GitHub`
      : people.invited ? t`Bạn có lời mời chưa nhận` : people.mayPush === false ? t`Bạn chỉ lấy list` : t`List của ${people.me}`,
    text: people && !people.me ? t`Lấy list thì không cần. Chỉ người được mời vào repo mới đẩy list lên được.`
      : people?.invited ? t`Bấm Accept trên trang GitHub, rồi quay lại đây là đẩy list được.`
      : people?.mayPush === false ? t`Muốn đẩy thì nhờ chủ repo mời bạn ở Settings, Collaborators trên GitHub.`
      : mine ? t`Đẩy lần cuối ${ago(mine.time)}, có ${mine.own} mod tự thêm.`
      : t`Bạn chưa đẩy list lần nào.`,
    action: people && !people.me ? <button className="main" disabled={working} onClick={() => void signIn()}>{t`Đăng nhập GitHub`}</button>
      : people?.invited ? <button className="main" disabled={working} onClick={() => void api.openRepo(true).catch(fail)}>{t`Mở lời mời`}</button>
      : <button className="main" disabled={working || !people || people.mayPush === false} onClick={askPush}>{t`Đồng bộ lên GitHub`}</button>,
  } : tab === "setup" ? {
    title: working ? t`Đang cài` : work?.state === "bad" ? t`Chưa cài xong` : look?.problem ? t`Chưa cài được ở đây` : look?.begun ? t`Sẵn sàng cài tiếp` : t`Sẵn sàng cài`,
    text: working ? (stopping ? t`Đang dừng` : log.step ? `${say(log.step.title)}${percent100 === null ? "" : `, ${percent100}%`}` : work.text)
      : work?.state === "bad" ? work.text : (look?.problem && say(look.problem.message)) ?? t`Bấm một lần, app tải và cài hết các phần còn thiếu.`,
    action: working ? <button disabled={stopping} onClick={stop}>{t`Dừng`}</button>
      : <button className="main" disabled={!look || !!look.problem} onClick={() => void setup()}>{look?.begun ? t`Cài tiếp` : t`Cài`}</button>,
  } : tab === "log" ? {
    title: work?.title ?? t`Chưa chạy việc gì`,
    text: !work ? t`Nhật ký trống.`
      : working ? (stopping ? t`Đang dừng` : log.step ? `${say(log.step.title)}${percent100 === null ? "" : `, ${percent100}%`}` : work.text)
      : work.text,
    action: working ? <button disabled={stopping} onClick={stop}>{t`Dừng`}</button> : null,
  } : { title: status, text: under, action: mainButton };
  // Only mods from the list of G.A.M.M.A. have an address to fetch them from again.
  const mendable = lines.some((l) => l.number !== null && trouble.has(l.name));
  const home = tab === "play" || (!installed && tab !== "setup");
  const fill = percent100 !== null && <div className="fill" style={{ transform: `scaleX(${percent100 / 100})` }} />;
  const newer = newsOf(news, offer);
  const onlyApp = offer && !news?.gamma && !news?.xrrazom?.new ? offer : null;
  const razom = xrrazom ?? news?.xrrazom?.here;

  return (
    <div className="app" data-drop={dropping || undefined} data-arriving={arriving || undefined}>
      <Zone src={scene?.src ?? null} dim={!home && !dropping} live={home && !ask} near={near} dropping={dropping} busy={working} storm={running} />
      <nav className="top">
        <button className="name" title={t`Giới thiệu`} onClick={() => setAsk({ kind: "about" })}>Anh Em Zone</button>
        {(
          <div className="tabs" role="tablist">
            {(installed ? tabs() : firstTabs()).map(([value, text]) => (
              <button key={value} role="tab" aria-selected={tab === value} onClick={() => setTab(value)}>
                {text}{value === (installed ? "log" : "setup") && working && <span className="tab-now">{percent100 === null ? t`đang chạy` : `${percent100}%`}</span>}
              </button>
            ))}
          </div>
        )}
        <span className="grow" />
        <button className="icon" disabled={!snap.undo || waiting} aria-label={t`Hoàn tác`} title={snap.undo ? t`Hoàn tác: ${say(snap.undo)}` : t`Chưa có gì để hoàn tác`} onClick={undo}><Undo2 size={16} /></button>
        <button className="icon" disabled={!snap.redo || waiting} aria-label={t`Làm lại`} title={snap.redo ? t`Làm lại: ${say(snap.redo)}` : t`Chưa có gì để làm lại`} onClick={redo}><Redo2 size={16} /></button>
        <button className="icon" aria-label={t`Cài đặt`} title={t`Cài đặt`} onClick={() => setAsk({ kind: "settings" })}><Gear size={16} /></button>
      </nav>

      {home ? (
        <main className="hero">
          <h1 data-long={status.length > 20 || undefined}>{status}</h1>
          <p>{under}</p>
          <div className="hero-strip">{fill}{strip}</div>
          <div className="buttons">
            {mainButton}{seeTrouble}
            {!installed && !working && <button onClick={() => void choose()}>{t`Đã có GAMMA`}</button>}
            {!waiting && (installed ? newer || mendable : onlyApp) && <button onClick={() => (onlyApp && !mendable ? setAsk({ kind: "app", offer: onlyApp }) : void planUpdates())}>{newer ?? t`Tải lại mod trống`}</button>}
            {installed && working && <button onClick={() => setTab("log")}>{t`Xem nhật ký`}</button>}
            <span className="grow" />
            <p className="where">{installed
              ? <>{scene?.place && <b>{say(scene.place)}</b>}{gammaName(gamma ?? "")}{razom && <><br />xrRazom {razom}</>}</>
              : t`Cài mod, sắp xếp mod và chơi, tất cả ở đây.`}</p>
          </div>
        </main>
      ) : (
        <div className="pda">
          {tab === "sync" ? (
            <Sync repo={snap.repo} people={people} problem={peopleProblem} locked={waiting}
              along={mine && snap.along && people?.mayPush !== false ? alongText(snap.along) : null} onAlong={() => setAsk({ kind: "push" })} onReload={() => void loadPeople()}
              onOpen={() => void api.openRepo().catch(fail)} onTake={(name) => void planTake(name)} />
          ) : tab === "setup" ? (
            <Setup look={look} step={log.step?.title} working={working} log={log.lines}
              problem={work?.state === "bad" ? { message: work.text, detail: work.detail ?? "" } : null}
              onPlace={() => void settle(api.setupPlace())} onAnomaly={(from) => onAnomaly.current(from, null)} onPage={(page) => void api.openPage(page).catch(fail)} />
          ) : tab === "log" ? <Log lines={log.lines} /> : (
            <main className="mods">
              <div className="tools">
                <label className="search"><Search size={14} />
                  <input ref={searchBox} value={search} placeholder={t`Tìm mod`} aria-label={t`Tìm mod`} onChange={(e) => setSearch(e.target.value)} />
                  {search && <button className="icon small" aria-label={t`Xóa ô tìm`} title={t`Xóa ô tìm`} onClick={() => setSearch("")}><X size={14} /></button>}
                </label>
                <select aria-label={t`Lọc`} value={show} onChange={(e) => setShow(e.target.value as Show)}>
                  {filters().map(([value, text]) => <option key={value} value={value}>{text}</option>)}
                </select>
                <button className="icon" disabled={narrowed || !groups.length} aria-label={anyOpen ? t`Thu gọn hết` : t`Mở hết`} title={anyOpen ? t`Thu gọn hết` : t`Mở hết`} onClick={() => openAll(!anyOpen)}>
                  {anyOpen ? <ChevronsDownUp size={16} /> : <ChevronsUpDown size={16} />}
                </button>
                <span className="quiet count grow">{narrowed ? t`${rows.filter((r) => r.line.kind === "mod").length} mod khớp` : active}</span>
                <button disabled={waiting} onClick={() => setAsk({ kind: "name", line: null, before: chosen[0]?.name ?? null })}><FolderPlus size={14} />{t`Thêm nhóm`}</button>
                <button disabled={!canInstall} onClick={() => api.chooseArchives().then(add, fail)}><PackagePlus size={14} />{t`Cài mod`}</button>
              </div>
              <div className="split">
                <div className="list-side">
                  <ModList ref={list} lines={lines} rows={rows} selected={selected} trouble={trouble} fresh={fresh} clash={clash} anchor={anchor}
                    canDrag={!narrowed && !waiting} locked={waiting}
                    onSelect={(names, from) => { setSelected(new Set(names)); setAnchor(from); }}
                    onToggle={toggle} onMove={move} onKey={onKey} onMenu={(line, x, y) => setMenu({ line, x, y })}
                    onOpen={openGroup} />
                  {rows.length === 0 && <p className="nothing">{narrowed ? (show === "trouble" && !search ? t`Không mod nào có vấn đề.` : t`Không có mod nào khớp.`) : t`Chưa có mod nào. Kéo file mod vào đây để cài.`}</p>}
                </div>
                {chosen.length > 0 && (
                  <Details api={api} lines={lines} selected={chosen} locked={waiting} known={known} about={about} onPage={openPage} finding={chosen.length === 1 ? findings?.find((f) => f.name === chosen[0]!.name) : undefined}
                    onClose={() => setSelected(EMPTY)} onPick={goTo} onToggle={toggle} onRemove={(names) => void remove(names)}
                    onRename={(line) => setAsk({ kind: "name", line, before: null })} onFolder={openFolder} />
                )}
              </div>
            </main>
          )}
          <section className={work?.state === "bad" && (tab === "log" || tab === "setup") ? "console bad" : "console"} data-wide={tab !== "mods" || undefined}>
            {fill}
            <div><h2>{bar.title}</h2><p title={bar.text}>{bar.text}</p></div>
            {tab === "mods" && strip}
            {bar.action}
          </section>
        </div>
      )}
      <section className="drop" aria-hidden={!dropping}><h2>{installed ? t`Thả ra để cài` : t`Thả ra để dùng`}</h2><p>{installed ? t`File zip, 7z, rar, hoặc cả thư mục mod.` : t`File Anomaly-1.5.3-Full.2.7z, hoặc thư mục Anomaly đang có.`}</p></section>

      {note && (
        <div ref={onTop} popover="manual" className={note.bad ? "note bad" : "note"} role={note.bad ? "alert" : "status"} key={note.id}>
          <span>{note.text}{note.detail && <details><summary>{t`Chi tiết`}</summary>{note.detail}</details>}</span>
          {note.undo && snap.undo && <button onClick={() => { setNote(null); undo(); }}>{t`Hoàn tác`}</button>}
          <button className="icon small" aria-label={t`Đóng`} title={t`Đóng`} onClick={() => setNote(null)}><X size={14} /></button>
        </div>
      )}

      {ask?.kind === "unpack" && (
        <Dialog title={t`Đang mở file mod`} progress={percent} actions={<button onClick={() => { stopped.current = true; queue.current = []; void api.stopPackage(); }}>{t`Dừng`}</button>}>
          <p className="path">{ask.file}</p>
          <p className="quiet">{percent === null ? t`Đang đọc file` : t`Đã giải nén ${percent}%`}</p>
        </Dialog>
      )}
      {ask?.kind === "install" && <Install key={ask.view.id} api={api} start={ask.view} problem={ask.problem} onDone={finish} onCancel={cancelInstall} />}
      {ask?.kind === "about" && <AboutApp snapshot={snap} onClose={() => setAsk(null)} onPage={(page) => void api.openPage(page).catch(fail)} />}
      {ask?.kind === "settings" && (
        <Settings api={api} snapshot={snap} onClose={() => setAsk(null)} onAbout={() => setAsk({ kind: "about" })} onFolder={() => void choose()}
          onOptions={(exe, spacewar) => void apply(api.setPlayOptions(exe, spacewar))} onGameSettings={() => launch(true)}
          onDeleteCopies={() => void apply(api.deleteOldCopies())}
          locked={waiting} news={news} onUpdate={() => void planUpdates()}
          onRepo={(value) => apply(api.setRepo(value)).then((ok) => { if (ok) setPeople(null); return ok; })} />
      )}
      {ask?.kind === "push" && <PushDialog repo={snap.repo} before={snap.along} first={!mine} onClose={() => setAsk(null)} onPush={(along) => void push(along)} />}
      {ask?.kind === "gone" && <GoneDialog names={ask.names} others={ask.others} onClose={() => { setAsk(null); setTab("sync"); }} onPush={() => void push(snap.along ?? EVERYTHING, true)} />}
      {ask?.kind === "take" && <TakeDialog preview={ask.preview} before={snap.take} onClose={() => { setAsk(null); setTab("sync"); }} onTake={(along) => void take(ask.preview, along)} />}
      {ask?.kind === "updates" && (
        <UpdatesDialog updates={ask.updates} snapshot={snap} others={(people?.players ?? []).flatMap((p) => (p.xrrazom && p.name !== people?.me ? [{ name: p.name, xrrazom: p.xrrazom }] : []))}
          onClose={() => { setAsk(null); setTab("play"); }} onAgain={() => void planUpdates()} onLauncher={() => void api.openPage("gamma").catch(fail)}
          onUpdate={(wanted) => void update(ask.updates, wanted)} />
      )}
      {appDialog}
      {ask?.kind === "list" && <ListDialog list={ask.list} onLater={() => putOff(ask.key)} onLook={() => { putOff(ask.key); void planTake(ask.list.by); }} />}
      {ask?.kind === "ready" && (
        <Dialog title={t`Đã cài xong GAMMA`} onClose={() => setAsk(null)}
          actions={<><button onClick={() => setAsk(null)}>{t`Để sau`}</button><button className="main" onClick={() => { setAsk(null); setTab("sync"); }}>{t`Xem list của anh em`}</button></>}>
          <p>{t`Lấy list của một người bạn để có cùng mod và chơi chung với họ. Bản GAMMA gốc thì bấm Chơi là vào được luôn.`}</p>
          {ask.ready.windows.length > 0 && <div className="notice bad">
            <p>{t`Windows còn thiếu ${ask.ready.windows.map((p) => PARTS[p]).join(t` và `)}, game có thể không mở được.`}</p>
            {ask.ready.windows.map((p) => <button key={p} className="link" onClick={() => void api.openPage(p).catch(fail)}>{t`Tải ${PARTS[p]}`}</button>)}
          </div>}
          {ask.ready.left.length > 0 && <details className="names">
            <summary>{t`${ask.ready.left.length} mod chưa tải được, bấm Tải lại mod trống sau`}</summary>
            <ul>{ask.ready.left.map((l) => <li key={l.name}>{l.name}: {say(l.why)}</li>)}</ul>
          </details>}
        </Dialog>
      )}
      {menu && chosen.length > 0 && <Menu key={`${menu.x} ${menu.y} ${menu.line.name}`} x={menu.x} y={menu.y} items={menuOf(menu.line)} onClose={closeMenu} />}
      {ask?.kind === "send" && <GroupPicker lines={lines} title={titles(ask.names)} onClose={() => setAsk(null)}
        onPick={(before, group) => { setAsk(null); void send(ask.names, before, t`Đã chuyển ${titles(ask.names)} tới ${group}.`); }} />}
      {ask?.kind === "left" && <LeftDialog left={ask.left} onClose={() => setAsk(null)} />}
      {ask?.kind === "trouble" && (
        <Dialog title={t`${ask.list.length} mod đang trống`} onClose={() => setAsk(null)}
          actions={<><button onClick={() => launch(false)}>{t`Vẫn chơi`}</button><button className="main" onClick={() => { setAsk(null); setTab("mods"); setSearch(""); setShow("trouble"); }}>{t`Xem mod`}</button></>}>
          <p>{t`Các mod này đang bật nhưng không có file, thường do tải hụt. Vào game sẽ thiếu đồ hoặc lỗi.`}</p>
          <ul className="plain">{ask.list.slice(0, 8).map((f) => <li key={f.name}>{f.title}</li>)}{ask.list.length > 8 && <li className="quiet">{t`và ${ask.list.length - 8} mod nữa`}</li>}</ul>
        </Dialog>
      )}
      {ask?.kind === "name" && (
        <NameDialog line={ask.line} onClose={() => setAsk(null)} onDone={async (title) => {
          const { line, before } = ask;
          const ok = await apply(line ? api.rename(line.name, title) : api.addGroup(title, before), line ? t`Đã đổi tên thành ${title}.` : t`Đã thêm nhóm ${title}.`);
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
    <Dialog title={props.line ? t`Đổi tên` : t`Thêm nhóm`} onClose={props.onClose}
      actions={<><button onClick={props.onClose}>{t`Thôi`}</button><button className="main" type="submit" form="name" disabled={!title.trim()}>{props.line ? t`Đổi tên` : t`Thêm`}</button></>}>
      <form id="name" onSubmit={(e) => { e.preventDefault(); void props.onDone(title.trim()); }}>
        <label className="field">{group ? t`Tên nhóm` : t`Tên mod`}<input data-first value={title} maxLength={100} onChange={(e) => setTitle(e.target.value)} /></label>
      </form>
    </Dialog>
  );
}
