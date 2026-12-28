import { expect, it } from "vitest";
import { authorsOf } from "./AboutApp";
import type { Line } from "./types";

const line = (author: string | null, kind: Line["kind"] = "mod"): Line => ({ name: "x", title: "x", author, number: 1, kind, on: true, missing: false });

it("thanks every author once, those with the most mods first", () => {
  expect(authorsOf([line("Utjan"), line("Grok"), line(null), line("Demonized"), line("Grok"), line("Nobody", "separator")]))
    .toEqual([["Grok", 2], ["Demonized", 1], ["Utjan", 1]]);
  expect(authorsOf([])).toEqual([]);
});
