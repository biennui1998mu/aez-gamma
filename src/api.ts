import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { Conflicts, Finding, GameEvent, PackageView, Problem, Snapshot, Start } from "./types";

export type DropEvent = { kind: "over" } | { kind: "leave" } | { kind: "drop"; paths: string[] };

export interface Api {
  start(): Promise<Start>;
  chooseFolder(): Promise<Snapshot | null>;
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
  install(name: string, over: string | null): Promise<{ snapshot: Snapshot; name: string; notes: string[] }>;
  play(settingsWindow: boolean): Promise<Snapshot>;
  setPlayOptions(exe: string | null, spacewar: boolean): Promise<Snapshot>;
  showFolder(name: string | null): Promise<void>;
  oldCopies(): Promise<number>;
  deleteOldCopies(): Promise<Snapshot>;
  onDrop(tell: (event: DropEvent) => void): () => void;
  onUnpacked(tell: (percent: number) => void): () => void;
  onGame(tell: (event: GameEvent) => void): () => void;
}

/** Listeners arrive later than React wants to remove them, so removal waits for them. */
const later = (listening: Promise<() => void>) => () => void listening.then((stop) => stop());

const real: Api = {
  start: () => invoke("start"),
  chooseFolder: () => invoke("choose_folder"),
  chooseArchives: () => invoke("choose_archives"),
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

export function asProblem(error: unknown): Problem {
  if (error && typeof error === "object" && "message" in error) {
    const { message, detail } = error as Partial<Problem>;
    return { message: String(message), detail: String(detail ?? "") };
  }
  return { message: "App gặp lỗi khi làm việc này.", detail: String(error) };
}

export const inApp = "__TAURI_INTERNALS__" in window;

/** Outside the app (a browser during development) a made-up installation answers instead. */
export async function connect(): Promise<Api> {
  if (inApp) return real;
  if (import.meta.env.DEV) return (await import("./mock")).mock();
  throw new Error("Trang này chỉ chạy trong Anh Em Zone Launcher.");
}
