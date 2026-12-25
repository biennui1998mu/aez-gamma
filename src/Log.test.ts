import { expect, it } from "vitest";
import { gather, type LogLine } from "./Log";

it("a meter replaces its last state, other lines stay", () => {
  let n = 0;
  const say = (text: string, again = false, tone: LogLine["tone"] = "output") => ({ kind: "log" as const, tone, text, again });
  const first = gather([], [say("git push", false, "command"), say("10%"), say("20%", true)], () => ++n);
  expect(first.map((l) => l.text)).toEqual(["git push", "20%"]);
  // Never over a command: its answer starts on a line of its own.
  expect(gather(first.slice(0, 1), [say("5%", true)], () => ++n).map((l) => l.text)).toEqual(["git push", "5%"]);
  expect(gather(first, Array.from({ length: 5000 }, (_, i) => say(`${i}`)), () => ++n)).toHaveLength(2000);
});
