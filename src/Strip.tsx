import { useEffect, useMemo, useRef, useState } from "react";
import type { Mark } from "./list";
import type { Line } from "./types";
import { t } from "./lang";

const GROUP_GAP = 4;
/** With only a few mods the marks stay marks instead of turning into blocks. */
const WIDEST = 12;

/** Every mod as one upright mark, in the order of the list: left loads first, right wins. */
export function Strip(props: { groups: Mark[][]; onPick?: (name: string) => void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [width, setWidth] = useState(0);
  const [hover, setHover] = useState<{ x: number; line: Line } | null>(null);

  const marks = useMemo(() => {
    const groups = props.groups.filter((g) => g.length > 0);
    const count = groups.reduce((sum, g) => sum + g.length, 0);
    if (!count || !width) return [];
    const gap = Math.min(GROUP_GAP, (width * 0.2) / groups.length);
    const step = Math.min(WIDEST, (width - gap * (groups.length - 1)) / count);
    let x = 0;
    return groups.flatMap((g) => {
      const list = g.map((mark, i) => ({ ...mark, x: x + i * step, step }));
      x += g.length * step + gap;
      return list;
    });
  }, [props.groups, width]);

  useEffect(() => {
    const element = canvas.current!;
    const watch = new ResizeObserver(([entry]) => setWidth(Math.floor(entry!.contentRect.width)));
    watch.observe(element);
    return () => watch.disconnect();
  }, []);

  useEffect(() => {
    const element = canvas.current!;
    const height = element.clientHeight;
    const scale = window.devicePixelRatio || 1;
    element.width = Math.round(width * scale);
    element.height = Math.round(height * scale);
    const pen = element.getContext("2d")!;
    pen.scale(scale, scale);
    const style = getComputedStyle(element);
    const bone = style.getPropertyValue("--bone").trim();
    const tan = style.getPropertyValue("--tan").trim();
    const rust = style.getPropertyValue("--rust").trim();
    for (const { look, x, step } of marks) {
      const bad = look === "bad";
      // Wide marks get a hair of space between them; narrow ones would turn to mist.
      const wide = Math.max(bad ? 3 : 0.5, step > 3 ? step - 1 : step);
      pen.globalAlpha = { bad: 1, mine: 1, on: 0.55, off: 0.16 }[look];
      pen.fillStyle = bad ? rust : look === "mine" ? bone : tan;
      const tall = bad || look === "mine" ? height : height * 0.72;
      pen.fillRect(x, height - tall, wide, tall);
    }
  }, [marks, width]);

  const find = (clientX: number) => {
    const x = clientX - canvas.current!.getBoundingClientRect().left;
    let best = marks[0];
    for (const mark of marks) if (mark.x <= x) best = mark;
    return best?.line && { x, line: best.line };
  };
  return (
    <div className={props.onPick ? "strip" : "strip still"}>
      <canvas
        ref={canvas}
        aria-hidden="true"
        onPointerMove={(e) => setHover(find(e.clientX) ?? null)}
        onPointerLeave={() => setHover(null)}
        onClick={(e) => {
          const found = find(e.clientX);
          if (found) props.onPick?.(found.line.name);
        }}
      />
      {hover && (
        <span className="strip-name" style={{ left: Math.max(0, Math.min(hover.x, width)), translate: `${-(hover.x / (width || 1)) * 100}% 0` }}>
          {hover.line.title}
          {!hover.line.on && <i>{t` đang tắt`}</i>}
        </span>
      )}
    </div>
  );
}
