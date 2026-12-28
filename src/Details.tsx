import { FolderOpen, X } from "lucide-react";
import { useEffect, useState } from "react";
import { AboutMod } from "./AboutMod";
import type { Api } from "./api";
import { groupsOf } from "./list";
import type { About, Conflicts, Finding, Line, Overlap } from "./types";
import { place, say, t } from "./lang";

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
                {o.count > o.files.length && <div>{t`và ${o.count - o.files.length} file nữa`}</div>}
                <button className="link" onClick={() => props.onPick(o.name)}>{t`Tới mod này`}</button>
              </div>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Which mods share files with this one. Null while that is being read, and for a mod that is off. */
export function useConflicts(api: Api, one: Line | null, lines: Line[]): Conflicts | null {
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
  return found && found.name === wanted ? found.result : null;
}

/** What is selected and what can be done with it. */
export function Details(props: {
  api: Api;
  lines: Line[];
  selected: Line[];
  finding: Finding | undefined;
  known: Conflicts | null;
  about: About | null;
  locked: boolean;
  onClose: () => void;
  onPick: (name: string) => void;
  onToggle: (names: string[], on: boolean) => void;
  onRemove: (names: string[]) => void;
  onRename: (line: Line) => void;
  onFolder: (name: string) => void;
  onPage: (name: string) => void;
}) {
  const { api, selected, lines, known } = props;
  const one = selected.length === 1 ? selected[0]! : null;
  const group = one?.kind === "separator" ? groupsOf(lines).find((g) => g.head?.name === one.name) : undefined;
  const names = group ? group.mods.map((m) => m.name) : selected.filter((l) => l.kind === "mod").map((l) => l.name);
  const title = one ? one.title : t`${selected.length} mod đang chọn`;
  return (
    <aside className="details">
      <header>
        <h2 title={one?.name}>{title}</h2>
        <button className="icon" aria-label={t`Đóng`} title={t`Đóng`} onClick={props.onClose}><X size={16} /></button>
      </header>
      <div className="details-body">
        {one?.kind === "mod" && (
          <p className="quiet">
            {one.author ? t`${one.author}, số ${one.number} trong G.A.M.M.A.` : one.number ? t`Số ${one.number} trong G.A.M.M.A.` : t`Mod tự thêm`}
            {known && t`, ${known.total.toLocaleString(place())} file`}
          </p>
        )}
        {group && <p className="quiet">{t`${group.mods.length} mod, ${group.mods.filter((m) => m.on).length} đang bật`}</p>}
        {props.finding && (
          <p className="notice bad">
            {(props.finding.expected && say(props.finding.expected)) ?? (props.finding.trouble === "missing" ? t`Mod này có trong danh sách nhưng thư mục đã mất.` : t`Mod này trống, thường do tải hụt. Kéo lại file mod vào để cài lại.`)}
          </p>
        )}
        <div className="buttons">
          {names.length > 0 && (one?.kind === "mod"
            ? <button disabled={props.locked} onClick={() => props.onToggle(names, !one.on)}>{one.on ? t`Tắt` : t`Bật`}</button>
            : <><button disabled={props.locked} onClick={() => props.onToggle(names, true)}>{t`Bật hết`}</button><button disabled={props.locked} onClick={() => props.onToggle(names, false)}>{t`Tắt hết`}</button></>)}
          {one && one.kind !== "fixed" && one.number === null && <button disabled={props.locked} onClick={() => props.onRename(one)}>{t`Đổi tên`}</button>}
          {one?.kind === "mod" && !one.missing && <button onClick={() => props.onFolder(one.name)}><FolderOpen size={14} />{t`Mở thư mục`}</button>}
          {one?.kind !== "fixed" && <button disabled={props.locked} onClick={() => props.onRemove(selected.map((l) => l.name))}>{group ? t`Bỏ nhóm` : t`Gỡ`}</button>}
        </div>
        {group && <p className="quiet">{t`Bỏ nhóm chỉ bỏ tên nhóm, các mod bên trong vẫn còn.`}</p>}
        {/* Below the buttons: it arrives later, and must not push one of them under the pointer. */}
        {one && props.about && <AboutMod key={one.name} api={api} name={one.name} about={props.about} onPage={() => props.onPage(one.name)} />}
        {known && known.wins.length + known.loses.length === 0 && <p className="quiet">{t`Không trùng file với mod nào.`}</p>}
        {known && <Overlaps title={t`Đè file của`} list={known.wins} lines={lines} onPick={props.onPick} />}
        {known && <Overlaps title={t`Bị đè bởi`} list={known.loses} lines={lines} onPick={props.onPick} />}
      </div>
    </aside>
  );
}
