import { ExternalLink, RotateCw } from "lucide-react";
import { useMemo } from "react";
import { marksOfText } from "./list";
import { Strip } from "./Strip";
import type { People, Player, Problem } from "./types";
import { ago, size } from "./words";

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
  return (
    <main className="sync">
      <div className="tools">
        <p className="quiet">Repo {props.repo}</p>
        <span className="grow" />
        {props.along && <><p className="quiet">{props.along}</p><button onClick={props.onAlong} disabled={props.locked}>Đổi</button></>}
        <button onClick={props.onReload} disabled={props.locked}><RotateCw size={14} />Tải lại</button>
        <button onClick={props.onOpen}><ExternalLink size={14} />Mở trên GitHub</button>
      </div>
      <div className="people">
        {problem ? <p className="notice bad">{problem.message}{problem.detail && <details><summary>Chi tiết</summary>{problem.detail}</details>}</p>
          : !people ? <p className="nothing">Đang đọc repo</p>
          : people.players.length === 0 ? <p className="nothing">Chưa ai đẩy list nào. Bấm Đồng bộ lên GitHub để đẩy list của bạn lên trước.</p>
          : people.players.map((p) => <Person key={p.name} player={p} mine={p.name === people.me} locked={props.locked} onTake={() => props.onTake(p.name)} />)}
      </div>
    </main>
  );
}

function Person(props: { player: Player; mine: boolean; locked: boolean; onTake: () => void }) {
  const { player } = props;
  const groups = useMemo(() => marksOfText(player.marks), [player.marks]);
  const more = [player.xrrazom && `xrRazom ${player.xrrazom}`, player.mcm && "cài đặt MCM", player.saves && `${player.saves} save`].filter(Boolean);
  return (
    <section className="person">
      <div>
        <h3>{player.name}{props.mine && <span className="quiet"> (bạn)</span>}</h3>
        <p className="quiet">{ago(player.time)}</p>
      </div>
      <div className="person-list">
        <Strip groups={groups} />
        <p className="quiet">{player.on} mod đang bật, {player.own ? `${player.own} mod tự thêm (${size(player.bytes)})` : "không có mod tự thêm"}, {player.gamma ? `GAMMA ${player.gamma}` : "không rõ bản GAMMA"}</p>
        {more.length > 0 && <p className="quiet">Kèm {more.join(", ")}</p>}
      </div>
      <button disabled={props.locked} onClick={props.onTake}>Lấy list</button>
    </section>
  );
}
