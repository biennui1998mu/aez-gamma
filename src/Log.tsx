import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Api } from "./api";
import type { JobEvent } from "./types";
import { say, sayLine, t } from "./lang";

export type LogLine = Extract<JobEvent, { kind: "log" }> & { id: number };

const MOST = 2000;

/** What the programs say, gathered and drawn at most once a frame. */
export function useLog(api: Api) {
  const [lines, setLines] = useState<LogLine[]>([]);
  const [step, setStep] = useState<{ title: string; done: number; total: number } | null>(null);
  const waiting = useRef<JobEvent[]>([]);
  const frame = useRef(0);
  const id = useRef(0);
  useEffect(() => {
    const flush = () => {
      frame.current = 0;
      const events = waiting.current;
      waiting.current = [];
      const last = events.findLast((e) => e.kind === "step");
      if (last) setStep(last);
      const said = events.filter((e) => e.kind === "log");
      if (said.length) setLines((old) => gather(old, said, () => ++id.current));
    };
    const stop = api.onJob((event) => {
      waiting.current.push(event);
      // A hidden window gets no frames, but its log must not pile up.
      frame.current ||= window.setTimeout(flush, 50);
    });
    return () => {
      stop();
      clearTimeout(frame.current);
      frame.current = 0;
    };
  }, [api]);
  return { lines, step, clearStep: () => setStep(null) };
}

/** A meter takes the place of its last state, as in a terminal. */
export function gather(old: LogLine[], events: Extract<JobEvent, { kind: "log" }>[], id: () => number): LogLine[] {
  const next = [...old];
  for (const event of events) {
    if (event.again && next.at(-1)?.tone === "output") next[next.length - 1] = { ...event, id: next.at(-1)!.id };
    else next.push({ ...event, id: id() });
  }
  return next.slice(-MOST);
}

export function Log(props: { lines: LogLine[] }) {
  const box = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  useLayoutEffect(() => {
    if (following.current) box.current!.scrollTop = box.current!.scrollHeight;
  }, [props.lines]);
  return (
    <main className="log" ref={box} tabIndex={0} aria-label={t`Nhật ký`}
      onScroll={(e) => { const b = e.currentTarget; following.current = b.scrollHeight - b.scrollTop - b.clientHeight < 40; }}>
      {props.lines.length === 0 && <p className="quiet">{t`Khi đồng bộ hoặc cập nhật GAMMA, mọi lệnh app chạy và những gì tải về sẽ hiện ở đây.`}</p>}
      {props.lines.map((line) => <div key={line.id} className={line.tone}>{line.tone === "bad" ? sayLine(line.text) : say(line.text)}</div>)}
    </main>
  );
}
