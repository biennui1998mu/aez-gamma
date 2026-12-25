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
  install: { root: string; gameDir: string; version: string | null } | null;
  /** Lowest priority first; a mod further down wins. */
  lines: Line[];
  undo: string | null;
  redo: string | null;
  busy: "game" | "mod_organizer" | "gamma_launcher" | null;
  running: boolean;
  exe: string | null;
  exes: string[];
  spacewar: boolean;
  /** A change that was cut off and has just been put back. */
  recovered: string | null;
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
  /** Installed mods without files, which this may be meant to mend. */
  broken: string[];
  notes: string[];
}

export type GameEvent = { kind: "started" } | { kind: "closed"; code: number } | { kind: "failed"; error: Problem };
