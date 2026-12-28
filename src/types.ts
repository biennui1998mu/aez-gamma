export interface Line {
  name: string;
  title: string;
  author: string | null;
  number: number | null;
  kind: "mod" | "separator" | "fixed";
  on: boolean;
  missing: boolean;
}

export interface Snapshot {
  /** The version of this app. */
  app: string;
  /** `xrrazom`: as far as it is known without asking the author's page. */
  install: { root: string; gameDir: string; version: string | null; gamma: string; xrrazom: string | null } | null;
  /** An installation from nothing was begun and is not finished. */
  unfinished: boolean;
  /** Lowest priority first; a mod further down wins. */
  lines: Line[];
  undo: string | null;
  redo: string | null;
  busy: "game" | "mod_organizer" | "gamma_launcher" | null;
  running: boolean;
  exe: string | null;
  exes: string[];
  spacewar: boolean;
  /** Where lists are shared. */
  repo: string;
  /** What goes up with the list, and what comes along with somebody else's. Null: not asked yet. */
  along: Extras | null;
  take: Extras | null;
  /** A change that was cut off and has just been put back. */
  recovered: string | null;
}

export type WindowsPart = "visual_c" | "direct_x";
/** The makers' own pages. */
export type Page = "anomaly" | "gamma" | "organizer" | "author" | "source" | "issues" | WindowsPart;

/** How far an installation from nothing is, by what lies on the disk. */
export interface SetupLook {
  root: string;
  gameDir: string;
  archive: string | null;
  begun: boolean;
  /** Missing parts of Windows. */
  windows: WindowsPart[];
  tools: boolean;
  game: "here" | "archive" | "wanted";
  /** In place, and how many it will be. Null before the first start. */
  mods: [number, number] | null;
  free: number | null;
  need: number;
  /** Why it cannot be put there. */
  problem: Problem | null;
}
export interface Ready {
  snapshot: Snapshot;
  left: Left[];
  windows: WindowsPart[];
}

export interface Extras {
  xrrazom: boolean;
  mcm: boolean;
  saves: boolean;
}

export interface Problem {
  message: string;
  detail: string;
}

export interface Start {
  snapshot: Snapshot;
  recovered: string | null;
  problem: Problem | null;
}

export interface Finding {
  name: string;
  title: string;
  trouble: "missing" | "empty";
  expected: string | null;
}

export interface Overlap {
  name: string;
  files: string[];
  count: number;
}
export interface Conflicts {
  total: number;
  wins: Overlap[];
  loses: Overlap[];
}

/** What a mod says about itself. */
export interface About {
  text: string | null;
  /** Paths in the mod folder, or `https:` addresses of GitHub. */
  pictures: string[];
  page: string | null;
  /** The file it was installed from, while that is still there. */
  archive: string | null;
  /** That file is as large as the one installed. */
  same: boolean;
}

export interface Part {
  path: string;
  files: number;
  picked: boolean;
}

export type GroupKind = "exactly_one" | "at_most_one" | "at_least_one" | "all" | "any";
export interface Choice {
  name: string;
  description: string;
  image: string | null;
  kind: "required" | "recommended" | "optional" | "could_be_usable" | "not_usable";
  picked: boolean;
}
export interface Step {
  index: number;
  name: string;
  groups: { name: string; kind: GroupKind; choices: Choice[] }[];
}
export interface PackageView {
  id: number;
  name: string;
  file: string;
  parts: Part[] | null;
  questions: { name: string; image: string | null; steps: Step[] } | null;
  older: string[];
  /** Said when a mod is being installed again. */
  again?: string;
  /** Installed mods without files, which this may be meant to mend. */
  broken: string[];
  notes: string[];
}

export type GameEvent = { kind: "started" } | { kind: "closed"; code: number } | { kind: "failed"; error: Problem };

export type JobEvent =
  | { kind: "log"; tone: "command" | "output" | "good" | "bad"; text: string; again: boolean }
  | { kind: "step"; title: string; done: number; total: number };

export interface Player {
  name: string;
  /** Seconds since 1970. */
  time: number;
  gamma: string;
  on: number;
  own: number;
  bytes: number;
  /** A letter for each line of the list: `|` group, `m` own mod, `g` of G.A.M.M.A., `.` off. */
  marks: string;
  xrrazom: string | null;
  mcm: boolean;
  saves: number;
}
export interface People {
  players: Player[];
  /** Who is signed in on this PC, if anybody. */
  me: string | null;
  /** `false`: signed in, but not let in. `null`: not known. */
  mayPush: boolean | null;
  /** An invitation waits for `me`. */
  invited: boolean;
  /** Only known to those who may push themselves. */
  writers: { name: string; waiting: boolean }[] | null;
}
export interface Pushed {
  by: string;
  mods: number;
  files: number;
  bytes: number;
  sentFiles: number;
  sentBytes: number;
  tooBig: string[];
  same: boolean;
  /** Up there but not on this PC. Then nothing was sent and the player is asked. */
  gone: string[];
  /** Settings and saves up there that another PC sent. The player is asked too. */
  others: string[];
  xrrazom: string | null;
  mcm: boolean;
  saves: number;
  notes: string[];
}
export interface TakePreview {
  by: string;
  time: number;
  newMods: string[];
  changedMods: string[];
  off: string[];
  on: string[];
  order: boolean;
  downloadFiles: number;
  downloadBytes: number;
  missing: string[];
  differs: string[];
  tooBig: string[];
  gammaHere: string;
  gammaThere: string;
  /** Null when the same release is here already. */
  xrrazom: { version: string; old: string | null; files: number; bytes: number } | null;
  mcm: boolean;
  /** Names the new saves will get. */
  saves: string[];
  savesBytes: number;
  notes: string[];
  nothing: boolean;
}
export interface GammaPreview {
  from: string;
  to: string;
  news: string[];
  newMods: string[];
  changedMods: string[];
  mended: string[];
  files: number;
  fromModdb: number;
  fromElsewhere: number;
  atHand: number;
  kept: string[];
  replaced: string[];
  nothing: boolean;
}
export interface GammaUpdate {
  preview: GammaPreview;
  reach: "open" | "open_with_other_names" | "closed" | null;
}
/** Null: could not be asked. */
export interface News {
  gamma: boolean | null;
  xrrazom: { here: string | null; ownBuild: boolean; new: string | null } | null;
  launcher: Launcher | null;
  /** A newer list of the player whose list is in use here. */
  list: { by: string; time: number } | null;
}
/** A newer version of this app. */
export interface Offer {
  version: string;
  size: number;
  notes: string[];
}
export interface Launcher {
  here: string;
  new: string | null;
}
export interface Wanted {
  gamma: boolean;
  xrrazom: boolean;
  app: boolean;
}
export interface Trouble {
  what: keyof Wanted;
  error: Problem;
}
export interface XrrazomPreview {
  version: string;
  /** As `2026-12-26`. */
  day: string;
  old: string | null;
  ownBuild: boolean;
  /** The release here is gone from the author's page and might even be the newer one. */
  unsure: boolean;
  /** The mod is switched off, and stays so. */
  off: boolean;
  fresh: boolean;
  files: number;
  modName: string;
  bytes: number;
  edited: string[];
  over: { name: string; files: string[] }[];
}
/** Null: nothing newer, or there is a trouble with it. */
export interface Updates {
  gamma: GammaUpdate | null;
  xrrazom: XrrazomPreview | null;
  app: Offer | null;
  launcher: Launcher | null;
  troubles: Trouble[];
}
export interface Updated {
  snapshot: Snapshot;
  done: (keyof Wanted)[];
  left: Left[];
  failed: Trouble | null;
}
export interface Left {
  name: string;
  why: string;
}
