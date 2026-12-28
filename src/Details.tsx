import { FolderOpen, X } from "lucide-react";
import { useEffect, useState } from "react";
import type { Api } from "./api";
import { groupsOf } from "./list";
import type { Conflicts, Finding, Line, Overlap } from "./types";

function Overlaps(props: { title: string; list: Overlap[]; lines: Line[]; onPick: (name: string) => void }) {
  const [open, setOpen] = useState<string | null>(null);
  if (!props.list.length) return null;
  return (
    <section>
      <h3>{props.title}</h3>
      <ul className="overlaps">
        {props.list.map((o) => (
          <li key={o.name}>
            <button className="overlap" aria-expanded={open === o.name} onClick={() => setOpen(open === o.name ? null : o.name)}>
              <span>{props.lines.find((l) => l.name === o.name)?.title ?? o.name}</span>
              <b>{o.count}</b>
            </button>
            {open === o.name && (
              <div className="files">
                {o.files.map((f) => <div key={f} title={f}>{f}</div>)}
                {o.count > o.files.length && <div>và {o.count - o.files.length} file nữa</div>}
                <button className="link" onClick={() => props.onPick(o.name)}>Tới mod này</button>
              </div>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** What is selected and what can be done with it. */
export function Details(props: {
  api: Api;
  lines: Line[];
  selected: Line[];
  finding: Finding | undefined;
  locked: boolean;
  onClose: () => void;
  onPick: (name: string) => void;
  onToggle: (names: string[], on: boolean) => void;
  onRemove: (names: string[]) => void;
  onRename: (line: Line) => void;
  onFolder: (name: string) => void;
}) {
  const { api, selected, lines } = props;
  const one = selected.length === 1 ? selected[0]! : null;
  const group = one?.kind === "separator" ? groupsOf(lines).find((g) => g.head?.name === one.name) : undefined;
  const wanted = one?.kind === "mod" && one.on && !one.missing ? one.name : null;
  const [found, setFound] = useState<{ name: string; result: Conflicts | null } | null>(null);
  useEffect(() => {
    if (!wanted) return;
    let stale = false;
    // Arrowing through the list should not start a scan at every stop.
    const timer = setTimeout(() => {
      api.conflicts(wanted).then((result) => !stale && setFound({ name: wanted, result }), () => !stale && setFound({ name: wanted, result: null }));
    }, 120);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [api, wanted, lines]);
  const known = found && found.name === wanted ? found.result : null;

  const names = group ? group.mods.map((m) => m.name) : selected.filter((l) => l.kind === "mod").map((l) => l.name);
  const title = one ? one.title : `${selected.length} mod đang chọn`;
  return (
    <aside className="details">
      <header>
        <h2 title={one?.name}>{title}</h2>
        <button className="icon" aria-label="Đóng" title="Đóng" onClick={props.onClose}><X size={16} /></button>
      </header>
      <div className="details-body">
        {one?.kind === "mod" && (
          <p className="quiet">
            {one.author ? `${one.author}, số ${one.number} trong G.A.M.M.A.` : one.number ? `Số ${one.number} trong G.A.M.M.A.` : "Mod tự thêm"}
            {known && `, ${known.total.toLocaleString("vi")} file`}
          </p>
        )}
        {group && <p className="quiet">{group.mods.length} mod, {group.mods.filter((m) => m.on).length} đang bật</p>}
        {props.finding && (
          <p className="notice bad">
            {props.finding.expected ?? (props.finding.trouble === "missing" ? "Mod này có trong danh sách nhưng thư mục đã mất." : "Mod này trống, thường do tải hụt. Kéo lại file mod vào để cài lại.")}
          </p>
        )}
        <div className="buttons">
          {names.length > 0 && (one?.kind === "mod"
            ? <button disabled={props.locked} onClick={() => props.onToggle(names, !one.on)}>{one.on ? "Tắt" : "Bật"}</button>
            : <><button disabled={props.locked} onClick={() => props.onToggle(names, true)}>Bật hết</button><button disabled={props.locked} onClick={() => props.onToggle(names, false)}>Tắt hết</button></>)}
          {one && one.kind !== "fixed" && one.number === null && <button disabled={props.locked} onClick={() => props.onRename(one)}>Đổi tên</button>}
          {one?.kind === "mod" && !one.missing && <button onClick={() => props.onFolder(one.name)}><FolderOpen size={14} />Mở thư mục</button>}
          {one?.kind !== "fixed" && <button disabled={props.locked} onClick={() => props.onRemove(selected.map((l) => l.name))}>{group ? "Bỏ nhóm" : "Gỡ"}</button>}
        </div>
        {group && <p className="quiet">Bỏ nhóm chỉ bỏ tên nhóm, các mod bên trong vẫn còn.</p>}
        {known && known.wins.length + known.loses.length === 0 && <p className="quiet">Không trùng file với mod nào.</p>}
        {known && <Overlaps title="Đè file của" list={known.wins} lines={lines} onPick={props.onPick} />}
        {known && <Overlaps title="Bị đè bởi" list={known.loses} lines={lines} onPick={props.onPick} />}
      </div>
    </aside>
  );
}
