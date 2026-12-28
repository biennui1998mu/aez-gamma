import { useEffect, useState } from "react";
import { Option } from "./Along";
import { Dialog } from "./Dialog";
import { Names } from "./Previews";
import type { News, Offer, Problem, Snapshot, Updates, Wanted } from "./types";
import { ago, bare, gammaName, size } from "./words";
import { say, t } from "./lang";

/** What the button beside Chơi is about, or nothing when all is up to date. */
export function newsOf(news: News | null, offer: Offer | null): string | null {
  const names = [news?.gamma && "GAMMA", news?.xrrazom?.new && "xrRazom", offer && "app"].filter((n) => !!n);
  return names.length > 1 ? t`Cập nhật` : names[0] ? t`Cập nhật ${names[0]}` : null;
}

/** What opens by itself: the app first, because a mended app may be what the list needs. `later` holds what was put off. */
export function popupOf(news: News | null, offer: Offer | null, later: ReadonlySet<string>): { key: string; kind: "app" | "list" } | null {
  const app = offer && `app ${offer.version}`;
  if (app && !later.has(app)) return { key: app, kind: "app" };
  const list = news?.list && `list ${news.list.by} ${news.list.time}`;
  if (list && !later.has(list)) return { key: list, kind: "list" };
  return null;
}

/** What is on already without asking: everything newer, but nothing the player does not have or built himself. */
export function firstChoice(u: Updates): Wanted {
  return { gamma: !!u.gamma, xrrazom: !!u.xrrazom && !u.xrrazom.fresh && !u.xrrazom.ownBuild && !u.xrrazom.unsure, app: !!u.app };
}

const LABELS = { gamma: "GAMMA", xrrazom: "xrRazom", app: "app" } as const;

export function UpdatesDialog(props: {
  updates: Updates; snapshot: Snapshot; /** Others in the group and the xrRazom they shared last. */ others: { name: string; xrrazom: string }[];
  onClose: () => void; onAgain: () => void; onUpdate: (wanted: Wanted) => void; onLauncher: () => void;
}) {
  const { updates: u, snapshot } = props;
  const [on, setOn] = useState(() => firstChoice(u));
  const flip = (key: keyof Wanted) => setOn((now) => ({ ...now, [key]: !now[key] }));
  const { gamma, xrrazom: x, app } = u;
  const failed = new Set(u.troubles.map((trouble) => trouble.what));
  const fine = [
    !gamma && !failed.has("gamma") && gammaName(snapshot.install?.gamma ?? ""),
    !x && !failed.has("xrrazom") && snapshot.install?.xrrazom && `xrRazom ${snapshot.install.xrrazom}`,
    !app && !failed.has("app") && `app ${snapshot.app}`,
    u.launcher && !u.launcher.new && `GAMMA Launcher ${u.launcher.here}`,
  ].filter((n) => !!n).join(", ");
  const some = !!(gamma || x || app);
  const blocked = on.gamma && gamma?.reach === "closed";
  const bytes = (on.xrrazom && x ? x.bytes : 0) + (on.app && app ? app.size : 0);
  const apart = x ? props.others.filter((o) => o.xrrazom !== x.version) : [];
  const g = gamma?.preview;

  return (
    <Dialog title={some ? t`Có bản mới` : u.troubles.length ? t`Chưa kiểm tra được hết` : t`Mọi thứ đã mới nhất`} onClose={props.onClose}
      actions={!some ? <>{u.troubles.length > 0 && <button onClick={props.onAgain}>{t`Thử lại`}</button>}<button className="main" onClick={props.onClose}>{t`Xong`}</button></> : <>
        {bytes > 0 && <span className="quiet">{t`Tải ${size(bytes)}`}{on.gamma && t`, chưa kể GAMMA`}</span>}
        <button onClick={props.onClose}>{t`Để sau`}</button>
        {blocked ? <button className="main" onClick={props.onAgain}>{t`Thử lại`}</button>
          : <button className="main" disabled={!on.gamma && !on.xrrazom && !on.app} onClick={() => props.onUpdate(on)}>{t`Cập nhật`}</button>}</>}>
      {some && <p>{t`Mod tự thêm, save và cài đặt của bạn vẫn giữ nguyên.`}{(gamma || x) && t` GAMMA và xrRazom cập nhật xong vẫn hoàn tác được.`}</p>}

      {gamma && g && <div>
        <Option name="GAMMA" on={on.gamma} onChange={() => flip("gamma")}
          words={g.from === g.to ? t`Bản ${g.to} đã mới nhất, nhưng có file cần tải lại.` : t`Từ bản ${g.from} lên ${g.to}.`} />
        <Names names={g.newMods}>{t`Thêm ${g.newMods.length} mod`}</Names>
        <Names names={g.changedMods}>{t`Đổi bản mới cho ${g.changedMods.length} mod`}</Names>
        <Names names={g.mended}>{t`Tải lại ${g.mended.length} mod đang trống`}</Names>
        {g.files > 0 && <p className="names-plain">{t`Thay ${g.files} file lẻ`}</p>}
        <Names names={g.kept}>{t`Giữ ${g.kept.length} file bạn đã sửa`}</Names>
        <Names names={g.replaced}>{t`Thay ${g.replaced.length} file bạn đã sửa bằng bản mới`}</Names>
        <Names names={g.news}>{t`Nhóm GAMMA ghi gì về bản này`}</Names>
        {blocked && <p className="notice bad">{t`Mạng đang chặn ModDB, nơi để ${g.fromModdb} file của bản này. Hãy bật VPN rồi bấm Thử lại, hoặc tắt GAMMA ở đây để cập nhật phần còn lại trước.`}</p>}
        {on.gamma && !blocked && g.fromModdb > 0 && <p className="notice">{t`${g.fromModdb} file nằm trên ModDB. App sẽ mở cửa sổ ModDB và tải lần lượt từng file. Nếu trang hỏi có phải người không, hãy tích vào ô đó.`}</p>}
      </div>}

      {x && <div>
        <Option name="xrRazom" on={on.xrrazom} onChange={() => flip("xrrazom")}
          words={x.fresh ? t`Chưa cài. Bản mới nhất là ${x.version}, cần có để chơi chung.`
            : x.ownBuild ? t`App không nhận ra bản đang có trên máy. Bật lên thì app thay bằng bản ${x.version}.`
            : x.unsure ? t`Bản ${x.old} trên máy không còn trên trang của tác giả, nên app không biết nó cũ hay mới hơn ${x.version}.`
            : x.old === x.version ? t`File game đã là bản ${x.version}, nhưng mod đi kèm còn cũ hoặc thiếu file.`
            : t`Từ bản ${x.old} lên ${x.version}.`} />
        <p className="names-plain">{x.fresh ? t`Thêm ${x.files} file vào thư mục game và mod ${bare(x.modName)}` : x.files > 0 ? t`Thay ${x.files} file trong thư mục game và mod ${bare(x.modName)}` : t`Thay mod ${bare(x.modName)}`}</p>
        <Names names={x.edited}>{t`${x.edited.length} file bạn đã sửa trong mod sẽ trở về bản của tác giả`}</Names>
        {x.over.map((o) => <Names key={o.name} names={o.files}>{t`Mod ${bare(o.name)} đang đè ${o.files.length} file của bản mới`}</Names>)}
        {on.xrrazom && <>
          {x.off && <p className="notice">{t`Mod ${bare(x.modName)} đang tắt và vẫn tắt sau khi cập nhật. Muốn chơi chung thì bật nó lên.`}</p>}
          {x.over.length > 0 && <p className="notice">{t`Mod đè lên có thể chưa hợp bản mới. Nếu game lỗi, hãy tắt mod đó thử trước.`}</p>}
          {((gamma && !on.gamma) || failed.has("gamma")) && <p className="notice bad">{t`Tác giả xrRazom dặn cập nhật GAMMA trước, nếu không game có thể văng lúc tải.`}</p>}
          <p className="notice">{t`Ai chơi chung cũng phải dùng bản ${x.version}. Cập nhật xong, bấm Đồng bộ lên GitHub để anh em lấy theo.`}{apart.length > 0 && t` Đang dùng bản khác: ${apart.map((o) => `${o.name} (${o.xrrazom})`).join(", ")}.`}</p>
        </>}
      </div>}

      {app && <div>
        <Option name="Anh Em Zone Launcher" on={on.app} onChange={() => flip("app")} words={t`Từ bản ${snapshot.app} lên ${app.version}. App tự đóng, cài rồi mở lại.`} />
        <Names names={app.notes}>{t`Có gì mới`}</Names>
      </div>}

      {u.launcher?.new && <div className="notice"><div className="setting">
        <div>{t`GAMMA Launcher có bản ${u.launcher.new}, máy bạn là ${u.launcher.here}. Không cần nó để chơi hay cập nhật ở đây. Muốn dùng thì tải tay từ trang của GAMMA.`}</div>
        <button onClick={props.onLauncher}>{t`Mở trang`}</button>
      </div></div>}
      {u.troubles.map((trouble) => (
        <div key={trouble.what} className="notice bad">{t`Chưa kiểm tra được ${LABELS[trouble.what]}: ${say(trouble.error.message)}`}
          {trouble.error.detail && <details><summary>{t`Chi tiết`}</summary>{say(trouble.error.detail)}</details>}</div>
      ))}
      {fine && <p className="quiet">{fine[0]!.toUpperCase() + fine.slice(1)}{some ? t` đã mới nhất.` : "."}</p>}
    </Dialog>
  );
}

/** Opens by itself when the app has a newer version, and stays until that is installed or put off. */
export function AppDialog(props: { offer: Offer; here: string | null; /** Of the download, when known. */ percent: number | null; onLater: () => void; onStop: () => void; onUpdate: () => Promise<Problem | null> }) {
  const { offer } = props;
  const [state, setState] = useState<"asking" | "loading" | "closing">("asking");
  const [problem, setProblem] = useState<Problem | null>(null);
  const start = async () => {
    setProblem(null);
    setState("loading");
    const failed = await props.onUpdate();
    setProblem(failed);
    setState(failed ? "asking" : "closing");
  };
  // Should the app still be here after that, the window must not stay locked behind this.
  useEffect(() => {
    if (state !== "closing") return;
    const timer = setTimeout(() => setState("asking"), 15000);
    return () => clearTimeout(timer);
  }, [state]);
  const busy = state !== "asking";
  return (
    <Dialog title={t`Có bản app mới`} progress={state === "loading" ? props.percent : null} onClose={busy ? undefined : props.onLater}
      actions={state === "closing" ? undefined : state === "loading" ? <button onClick={props.onStop}>{t`Dừng`}</button> : <>
        <span className="quiet">{t`Tải ${size(offer.size)}`}</span>
        <button onClick={props.onLater}>{t`Để sau`}</button>
        <button className="main" data-first onClick={() => void start()}>{problem ? t`Thử lại` : t`Cập nhật`}</button></>}>
      <p>{props.here ? t`Từ bản ${props.here} lên ${offer.version}.` : t`Bản ${offer.version} đã có.`}</p>
      {offer.notes.length > 0 && <ul className="plain">{offer.notes.map((n) => <li key={n}>{n}</li>)}</ul>}
      <p className="quiet">{state === "loading" ? t`Đang tải bản mới` : state === "closing" ? t`App đang đóng để cài, rồi tự mở lại sau vài giây.` : t`App tự đóng, cài rồi mở lại. Mod, save và cài đặt giữ nguyên.`}</p>
      {problem && <div className="notice bad">{problem.message}{problem.detail && <details><summary>{t`Chi tiết`}</summary>{problem.detail}</details>}</div>}
    </Dialog>
  );
}

/** Opens by itself when somebody whose list is in use here has pushed a newer one. */
export function ListDialog(props: { list: { by: string; time: number }; onLater: () => void; onLook: () => void }) {
  return (
    <Dialog title={t`${props.list.by} có list mới`} onClose={props.onLater}
      actions={<><button onClick={props.onLater}>{t`Để sau`}</button><button className="main" data-first onClick={props.onLook}>{t`Xem thay đổi`}</button></>}>
      <p>{t`Đẩy ${ago(props.list.time)}, mới hơn list bạn đang dùng.`}</p>
      <p className="quiet">{t`App cho xem sẽ thêm, đổi, tắt mod nào trước. Chưa đổi gì cho tới khi bạn bấm lấy.`}</p>
    </Dialog>
  );
}
