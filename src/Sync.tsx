import { ExternalLink, RotateCw } from "lucide-react";
import { useMemo } from "react";
import { marksOfText } from "./list";
import { peopleRows, type PersonRow } from "./people";
import { Strip } from "./Strip";
import type { People, Player, Problem } from "./types";
import { ago, size } from "./words";
import { t, useLang } from "./lang";

/** Everybody's lists, each with its own strip, so they can be compared at a glance. */
export function Sync(props: {
  repo: string;
  people: People | null;
  problem: Problem | null;
  locked: boolean;
  onReload: () => void;
  onOpen: () => void;
  along: string | null;
  onAlong: () => void;
  onTake: (name: string) => void;
}) {
  const { people, problem } = props;
  const lang = useLang();
  const rows = useMemo(() => (people ? peopleRows(people) : []), [people, lang]);
  return (
    <main className="sync">
      <div className="tools">
        <p className="quiet">{t`Repo ${props.repo}`}</p>
        <span className="grow" />
        {props.along && <><p className="quiet">{props.along}</p><button onClick={props.onAlong} disabled={props.locked}>{t`Đổi`}</button></>}
        <button onClick={props.onReload} disabled={props.locked}><RotateCw size={14} />{t`Tải lại`}</button>
        <button onClick={props.onOpen}><ExternalLink size={14} />{t`Mở trên GitHub`}</button>
      </div>
      <div className="people">
        {problem ? <p className="notice bad">{problem.message}{problem.detail && <details><summary>{t`Chi tiết`}</summary>{problem.detail}</details>}</p>
          : !people ? <p className="nothing">{t`Đang đọc repo`}</p>
          : rows.length === 0 ? <p className="nothing">{t`Chưa ai đẩy list nào.`}</p>
          : rows.map((r) => <Person key={r.name} row={r} mine={r.name.toLowerCase() === people.me?.toLowerCase()} locked={props.locked} onTake={() => props.onTake(r.name)} />)}
      </div>
    </main>
  );
}

function Person(props: { row: PersonRow; mine: boolean; locked: boolean; onTake: () => void }) {
  const { name, player, right } = props.row;
  return (
    <section className="person">
      <div>
        <h3>{name}{props.mine && <span className="quiet">{t` (bạn)`}</span>}</h3>
        {player && <p className="quiet">{ago(player.time)}</p>}
        {right && <p className="quiet">{right}</p>}
      </div>
      {player ? <List player={player} /> : <p className="quiet">{t`Chưa đẩy list nào`}</p>}
      {player && <button disabled={props.locked} onClick={props.onTake}>{t`Lấy list`}</button>}
    </section>
  );
}

function List({ player }: { player: Player }) {
  const groups = useMemo(() => marksOfText(player.marks), [player.marks]);
  const more = [player.xrrazom && `xrRazom ${player.xrrazom}`, player.mcm && t`cài đặt MCM`, player.saves && t`${player.saves} save`].filter(Boolean);
  return (
    <div className="person-list">
      <Strip groups={groups} />
      <p className="quiet">{t`${player.on} mod đang bật, ${player.own ? t`${player.own} mod tự thêm (${size(player.bytes)})` : t`không có mod tự thêm`}, ${player.gamma ? `GAMMA ${player.gamma}` : t`không rõ bản GAMMA`}`}</p>
      {more.length > 0 && <p className="quiet">{t`Kèm ${more.join(", ")}`}</p>}
    </div>
  );
}
