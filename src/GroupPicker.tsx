import { useState } from "react";
import { Dialog } from "./Dialog";
import { endOfGroup, groupsOf, plain } from "./list";
import type { Line } from "./types";
import { t } from "./lang";

/** Sends mods straight to a group, which in a list of 800 beats dragging. */
export function GroupPicker(props: { lines: Line[]; title: string; onClose: () => void; onPick: (before: string | null, group: string) => void }) {
  const [search, setSearch] = useState("");
  const words = plain(search).split(/\s+/).filter(Boolean);
  const groups = groupsOf(props.lines).filter((g) => g.head && words.every((w) => plain(g.head!.title).includes(w)));
  const pick = (group: Line) => props.onPick(endOfGroup(props.lines, group.name), group.title);
  return (
    <Dialog title={t`Chuyển ${props.title} tới nhóm`} onClose={props.onClose} actions={<button onClick={props.onClose}>{t`Thôi`}</button>}>
      <form onSubmit={(e) => { e.preventDefault(); if (words.length && groups[0]) pick(groups[0].head!); }}>
        <input data-first className="wide" value={search} placeholder={t`Tìm nhóm`} aria-label={t`Tìm nhóm`} onChange={(e) => setSearch(e.target.value)} />
      </form>
      <div className="pick">
        {groups.map((g) => <button key={g.head!.name} className="choice" onClick={() => pick(g.head!)}><span className="grow">{g.head!.title}</span><span className="quiet">{t`${g.mods.length} mod`}</span></button>)}
        {!groups.length && <p className="quiet">{t`Không có nhóm nào khớp.`}</p>}
      </div>
      <p className="quiet">{t`Mod vào cuối nhóm, nên thắng các mod khác trong nhóm khi trùng file.`}</p>
    </Dialog>
  );
}
