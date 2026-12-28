import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { About, Conflicts, Extras, Finding, GameEvent, JobEvent, News, Offer, Page, PackageView, People, Problem, Pushed, Ready, SetupLook, Snapshot, Start, TakePreview, Updated, Updates, Wanted } from "./types";
import { say, t } from "./lang";

export type DropEvent = { kind: "over" } | { kind: "leave" } | { kind: "drop"; paths: string[] };

export interface Api {
  start(): Promise<Start>;
  chooseFolder(): Promise<Snapshot | null>;
  setupLook(): Promise<SetupLook>;
  /** Null: the player closed the window for choosing. So too below. */
  setupPlace(): Promise<SetupLook | null>;
  setupAnomaly(from: "file" | "folder" | "net", path: string | null): Promise<SetupLook | null>;
  /** Opens it in the browser. */
  openPage(page: Page): Promise<void>;
  setupRun(): Promise<Ready>;
  chooseArchives(): Promise<string[]>;
  refresh(): Promise<Snapshot>;
  setOn(names: string[], on: boolean): Promise<Snapshot>;
  move(names: string[], before: string | null): Promise<Snapshot>;
  addGroup(title: string, before: string | null): Promise<Snapshot>;
  rename(name: string, title: string): Promise<Snapshot>;
  remove(names: string[]): Promise<Snapshot>;
  undo(): Promise<Snapshot>;
  redo(): Promise<Snapshot>;
  check(): Promise<Finding[]>;
  conflicts(name: string): Promise<Conflicts | null>;
  openPackage(path: string): Promise<PackageView>;
  stopPackage(): Promise<void>;
  closePackage(): Promise<void>;
  pickOption(step: number, group: number, choice: number): Promise<PackageView>;
  pickPart(index: number, on: boolean): Promise<PackageView>;
  picture(path: string): Promise<string | null>;
  /** `net`: what its page on GitHub says, or null. Without it only the mod's own files are read. */
  about(name: string, net: boolean): Promise<About | null>;
  modPicture(name: string, path: string): Promise<string | null>;
  openModPage(name: string): Promise<void>;
  install(name: string, over: string | null): Promise<{ snapshot: Snapshot; name: string; notes: string[] }>;
  play(settingsWindow: boolean): Promise<Snapshot>;
  setPlayOptions(exe: string | null, spacewar: boolean): Promise<Snapshot>;
  showFolder(name: string | null): Promise<void>;
  oldCopies(): Promise<number>;
  deleteOldCopies(): Promise<Snapshot>;
  scene(): Promise<{ src: string; place: string | null } | null>;
  setRepo(repo: string): Promise<Snapshot>;
  /** `invitation`: the page where the player says yes to it. */
  openRepo(invitation?: boolean): Promise<void>;
  people(): Promise<People>;
  signIn(): Promise<void>;
  push(dropGone: boolean, along: Extras): Promise<Pushed>;
  planList(name: string): Promise<TakePreview>;
  takeList(along: Extras): Promise<{ snapshot: Snapshot; undoable: boolean }>;
  checkUpdates(): Promise<News>;
  /** A newer version of the app itself. Works before a folder was chosen. */
  checkApp(): Promise<Offer | null>;
  /** Downloads it, starts its installer and closes the app. `alone`: the start failed, so leave the mods out of it. */
  updateApp(alone: boolean): Promise<void>;
  planUpdates(): Promise<Updates>;
  update(wanted: Wanted): Promise<Updated>;
  stopJob(): Promise<void>;
  onJob(tell: (event: JobEvent) => void): () => void;
  onDrop(tell: (event: DropEvent) => void): () => void;
  onUnpacked(tell: (percent: number) => void): () => void;
  onGame(tell: (event: GameEvent) => void): () => void;
}

/** Listeners arrive later than React wants to remove them, so removal waits for them. */
const later = (listening: Promise<() => void>) => () => void listening.then((stop) => stop());

const real: Api = {
  start: () => invoke("start"),
  chooseFolder: () => invoke("choose_folder", { title: t`Chọn thư mục GAMMA` }),
  setupLook: () => invoke("setup_look"),
  setupPlace: () => invoke("setup_place", { title: t`Chọn nơi cài, app tạo thư mục Anomaly và GAMMA trong đó` }),
  setupAnomaly: (from, path) => invoke("setup_anomaly", { from, path, title: from === "file" ? t`Chọn file Anomaly-1.5.3-Full.2.7z` : t`Chọn thư mục Anomaly đang có` }),
  openPage: (page) => invoke("open_page", { page }),
  setupRun: () => invoke("setup_run"),
  about: (name, net) => invoke("about", { name, net }),
  modPicture: (name, path) => invoke("mod_picture", { name, path }),
  openModPage: (name) => invoke("mod_page", { name }),
  chooseArchives: () => invoke("choose_archives", { title: t`Chọn file mod` }),
  refresh: () => invoke("refresh"),
  setOn: (names, on) => invoke("set_on", { names, on }),
  move: (names, before) => invoke("move_mods", { names, before }),
  addGroup: (title, before) => invoke("add_group", { title, before }),
  rename: (name, title) => invoke("rename", { name, title }),
  remove: (names) => invoke("remove", { names }),
  undo: () => invoke("undo"),
  redo: () => invoke("redo"),
  check: () => invoke("check"),
  conflicts: (name) => invoke("conflicts", { name }),
  openPackage: (path) => invoke("open_package", { path }),
  stopPackage: () => invoke("stop_package"),
  closePackage: () => invoke("close_package"),
  pickOption: (step, group, choice) => invoke("pick_option", { step, group, choice }),
  pickPart: (index, on) => invoke("pick_part", { index, on }),
  picture: (path) => invoke("picture", { path }),
  install: (name, over) => invoke("install", { name, over }),
  play: (settingsWindow) => invoke("play", { settingsWindow }),
  setPlayOptions: (exe, spacewar) => invoke("set_play_options", { exe, spacewar }),
  showFolder: (name) => invoke("show_folder", { name }),
  oldCopies: () => invoke("old_copies"),
  deleteOldCopies: () => invoke("delete_old_copies"),
  scene: () => invoke("scene"),
  setRepo: (repo) => invoke("set_repo", { repo }),
  openRepo: (invitation = false) => invoke("open_repo", { invitation }),
  people: () => invoke("sync_people"),
  signIn: () => invoke("sign_in"),
  push: (dropGone, along) => invoke("sync_push", { dropGone, along }),
  planList: (name) => invoke("sync_plan", { name }),
  takeList: (along) => invoke("sync_take", { along }),
  checkUpdates: () => invoke("updates_check"),
  checkApp: () => invoke("app_check"),
  updateApp: (alone) => invoke("app_update", { alone }),
  planUpdates: () => invoke("updates_plan"),
  update: (wanted) => invoke("updates_run", { wanted }),
  stopJob: () => invoke("stop_job"),
  onJob: (tell) => later(listen<JobEvent>("job", (e) => tell(e.payload))),
  onDrop: (tell) =>
    later(
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        if (payload.type === "drop") tell({ kind: "drop", paths: payload.paths });
        else if (payload.type === "leave") tell({ kind: "leave" });
        else tell({ kind: "over" });
      }),
    ),
  onUnpacked: (tell) => later(listen<number>("unpacked", (e) => tell(e.payload))),
  onGame: (tell) => later(listen<GameEvent>("game", (e) => tell(e.payload))),
};

/** Whatever went wrong, in the words of the player. */
export function asProblem(error: unknown): Problem {
  if (error && typeof error === "object" && "message" in error) {
    const { message, detail } = error as Partial<Problem>;
    return { message: say(String(message)), detail: say(String(detail ?? "")) };
  }
  return { message: t`App gặp lỗi khi làm việc này.`, detail: String(error) };
}

export const inApp = "__TAURI_INTERNALS__" in window;

/** Outside the app (a browser during development) a made-up installation answers instead. */
export async function connect(): Promise<Api> {
  if (inApp) return real;
  if (import.meta.env.DEV) return (await import("./mock")).mock();
  throw new Error(t`Trang này chỉ chạy trong Anh Em Zone Launcher.`);
}
