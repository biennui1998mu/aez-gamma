import { Check, ChevronDown, ChevronRight, TriangleAlert } from "lucide-react";
import { useEffect, useImperativeHandle, useMemo, useRef, useState, type PointerEvent, type Ref } from "react";
import { carried, dropBefore, gapAt, landing, offsetsOf, rowAt, type Row } from "./list";
import type { Line } from "./types";
import { t } from "./lang";

export interface ListHandle {
  show(name: string): void;
}

interface Drag {
  names: string[];
  title: string;
  group: boolean;
  gap: number;
  x: number;
  y: number;
}

const START_DISTANCE = 5;
const EDGE = 56;

export function ModList(props: {
  ref: Ref<ListHandle>;
  lines: Line[];
  rows: Row[];
  selected: ReadonlySet<string>;
  trouble: ReadonlySet<string>;
  fresh: ReadonlySet<string>;
  /** Mods that share files with the selected one: whether that one wins. */
  clash: ReadonlyMap<string, boolean>;
  canDrag: boolean;
  locked: boolean;
  onSelect: (names: string[], anchor: string) => void;
  anchor: string | null;
  onToggle: (names: string[], on: boolean) => void;
  onOpen: (group: string) => void;
  onMenu: (line: Line, x: number, y: number) => void;
  onMove: (names: string[], before: string | null) => void;
  onKey: (event: React.KeyboardEvent) => void;
}) {
  const { rows, lines, selected } = props;
  const box = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ top: 0, height: 600 });
  const [drag, setDrag] = useState<Drag | null>(null);
  const press = useRef<{ row: Row; x: number; y: number; id: number } | null>(null);
  const live = useRef<Drag | null>(null);
  const offsets = useMemo(() => offsetsOf(rows), [rows]);
  const total = offsets[offsets.length - 1]!;

  useEffect(() => {
    const element = box.current!;
    const measure = () => setView({ top: element.scrollTop, height: element.clientHeight });
    const watch = new ResizeObserver(measure);
    watch.observe(element);
    element.addEventListener("scroll", measure, { passive: true });
    return () => {
      watch.disconnect();
      element.removeEventListener("scroll", measure);
    };
  }, []);

  useImperativeHandle(props.ref, () => ({
    show(name) {
      const index = rows.findIndex((r) => r.line.name === name);
      const element = box.current;
      if (index < 0 || !element) return;
      const [top, bottom] = [offsets[index]!, offsets[index + 1]!];
      if (top < element.scrollTop || bottom > element.scrollTop + element.clientHeight) {
        element.scrollTop = top - element.clientHeight / 2;
      }
    },
  }));

  const update = (next: Drag | null) => {
    live.current = next;
    setDrag(next);
  };
  const gapUnder = (y: number, group: boolean) => {
    const element = box.current!;
    return landing(rows, gapAt(offsets, y - element.getBoundingClientRect().top + element.scrollTop), group);
  };

  // While a drag rests near an edge the list scrolls by itself.
  const dragging = drag !== null;
  useEffect(() => {
    if (!dragging) return;
    let frame = 0;
    const roll = () => {
      const [element, now] = [box.current, live.current];
      if (element && now) {
        const area = element.getBoundingClientRect();
        const above = area.top + EDGE - now.y;
        const below = now.y - (area.bottom - EDGE);
        const speed = above > 0 ? -above : below > 0 ? below : 0;
        if (speed) {
          element.scrollTop += Math.max(-24, Math.min(24, speed / 3));
          const gap = gapUnder(now.y, now.group);
          if (gap !== now.gap) update({ ...now, gap });
        }
      }
      frame = requestAnimationFrame(roll);
    };
    frame = requestAnimationFrame(roll);
    const cancel = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        press.current = null;
        update(null);
      }
    };
    window.addEventListener("keydown", cancel);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("keydown", cancel);
    };
  });

  const onPointerMove = (e: PointerEvent) => {
    const start = press.current;
    if (!start || !props.canDrag) return;
    const now = live.current;
    if (!now) {
      if (Math.hypot(e.clientX - start.x, e.clientY - start.y) < START_DISTANCE) return;
      box.current!.setPointerCapture(start.id);
      const names = carried(lines, start.row, selected);
      const group = start.row.kind === "group";
      const title = group || names.length === 1 ? start.row.line.title : t`${names.length} mod`;
      update({ names, title, group, gap: gapUnder(e.clientY, group), x: e.clientX, y: e.clientY });
      return;
    }
    update({ ...now, x: e.clientX, y: e.clientY, gap: gapUnder(e.clientY, now.group) });
  };
  const onPointerUp = () => {
    const done = live.current;
    press.current = null;
    if (done) {
      update(null);
      props.onMove(done.names, dropBefore(rows, done.gap));
    }
  };

  const select = (e: React.MouseEvent, name: string) => {
    const order = rows.filter((r) => r.kind === "mod").map((r) => r.line.name);
    if (e.shiftKey && props.anchor) {
      const [a, b] = [order.indexOf(props.anchor), order.indexOf(name)];
      if (a >= 0 && b >= 0) return props.onSelect(order.slice(Math.min(a, b), Math.max(a, b) + 1), props.anchor);
    }
    if (e.ctrlKey || e.metaKey) {
      const next = new Set(selected);
      if (!next.delete(name)) next.add(name);
      return props.onSelect([...next], name);
    }
    props.onSelect([name], name);
  };

  // From the keyboard the menu belongs to the row last touched.
  const onMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    const area = box.current!.getBoundingClientRect();
    const byKey = e.button !== 2;
    const index = byKey ? rows.findIndex((r) => r.line.name === props.anchor) : rowAt(offsets, e.clientY - area.top + box.current!.scrollTop);
    const row = rows[index];
    if (!row || live.current) return;
    press.current = null;
    if (!selected.has(row.line.name)) props.onSelect([row.line.name], row.line.name);
    if (byKey) props.onMenu(row.line, area.left + 40, area.top + offsets[index + 1]! - box.current!.scrollTop);
    else props.onMenu(row.line, e.clientX, e.clientY);
  };

  const first = Math.max(0, rowAt(offsets, view.top) - 6);
  const last = Math.min(rows.length, rowAt(offsets, view.top + view.height) + 7);
  const taken = new Set(drag?.names);

  return (
    <div
      ref={box}
      className={drag ? "list dragging" : "list"}
      role="listbox"
      aria-label={t`Danh sách mod`}
      aria-multiselectable="true"
      tabIndex={0}
      onKeyDown={props.onKey}
      onContextMenu={onMenu}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={() => {
        press.current = null;
        update(null);
      }}
    >
      {/* Room below the last row, so a message never hides the mod it is about. */}
      <div style={{ height: total + 96, position: "relative" }}>
        {rows.slice(first, last).map((row, i) => {
          const { line } = row;
          const index = first + i;
          const down = (e: PointerEvent) => {
            if (e.button === 0) press.current = { row, x: e.clientX, y: e.clientY, id: e.pointerId };
          };
          const marks = [
            row.kind,
            selected.has(line.name) && "selected",
            taken.has(line.name) && "taken",
            props.fresh.has(line.name) && "fresh",
            row.kind === "mod" && !line.on && "off",
          ].filter(Boolean).join(" ");
          const style = { transform: `translateY(${offsets[index]}px)` };
          if (row.kind === "group") {
            return (
              <div key={line.name} className={`row ${marks}`} style={style} role="option" aria-selected={selected.has(line.name)}
                onPointerDown={down} onClick={(e) => (e.detail === 2 ? props.onOpen(line.name) : props.onSelect([line.name], line.name))}>
                <button className="icon small" aria-label={row.open ? t`Thu gọn nhóm` : t`Mở nhóm`} title={row.open ? t`Thu gọn` : t`Mở ra`}
                  onPointerDown={(e) => e.stopPropagation()} onClick={(e) => { e.stopPropagation(); props.onOpen(line.name); }}>
                  {row.open ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                </button>
                <span className="row-title">{line.title}</span>
                <span className="row-count">{row.on === row.total ? row.total : `${row.on}/${row.total}`}</span>
              </div>
            );
          }
          return (
            <div key={line.name} className={`row ${marks}`} style={style} role="option" aria-selected={selected.has(line.name)}
              title={line.name} onPointerDown={down} onClick={(e) => select(e, line.name)}>
              <button className="tick" role="checkbox" aria-checked={line.on} aria-label={t`Bật ${line.title}`} disabled={line.kind === "fixed" || props.locked}
                onPointerDown={(e) => e.stopPropagation()}
                onClick={(e) => {
                  e.stopPropagation();
                  props.onToggle(selected.has(line.name) ? [...selected] : [line.name], !line.on);
                }}>
                {line.on && <Check size={10} strokeWidth={3} />}
              </button>
              <span className="row-title">{line.title}</span>
              {props.trouble.has(line.name) && <span className="row-trouble"><TriangleAlert size={12} />{line.missing ? t`Mất thư mục` : t`Trống`}</span>}
              {props.clash.has(line.name) && <span className="row-clash">{props.clash.get(line.name) ? t`bị đè` : t`đè lên`}</span>}
              <span className="row-author">{line.author}</span>
              <span className="row-number">{line.number}</span>
            </div>
          );
        })}
        {drag && <div className="drop-line" style={{ transform: `translateY(${offsets[drag.gap]! - 1}px)` }} />}
      </div>
      {drag && <div className="ghost" style={{ transform: `translate(${drag.x + 14}px, ${drag.y + 10}px)` }}>{drag.title}</div>}
    </div>
  );
}
