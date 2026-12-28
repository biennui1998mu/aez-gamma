import { useState } from "react";
import { Option } from "./Along";
import { Dialog } from "./Dialog";
import { Names } from "./Previews";
import type { News, Snapshot, Updates, Wanted } from "./types";
import { bare, gammaName, size } from "./words";

/** What the button beside Chơi is about, or nothing when all is up to date. */
export function newsOf(news: News | null): string | null {
  const names = [news?.gamma && "GAMMA", news?.xrrazom?.new && "xrRazom", news?.app && "app"].filter((n) => !!n);
  return names.length > 1 ? "Cập nhật" : names[0] ? `Cập nhật ${names[0]}` : null;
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
  const failed = new Set(u.troubles.map((t) => t.what));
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
    <Dialog title={some ? "Có bản mới" : u.troubles.length ? "Chưa kiểm tra được hết" : "Mọi thứ đã mới nhất"} onClose={props.onClose}
      actions={!some ? <>{u.troubles.length > 0 && <button onClick={props.onAgain}>Thử lại</button>}<button className="main" onClick={props.onClose}>Xong</button></> : <>
        {bytes > 0 && <span className="quiet">Tải {size(bytes)}{on.gamma && ", chưa kể GAMMA"}</span>}
        <button onClick={props.onClose}>Để sau</button>
        {blocked ? <button className="main" onClick={props.onAgain}>Thử lại</button>
          : <button className="main" disabled={!on.gamma && !on.xrrazom && !on.app} onClick={() => props.onUpdate(on)}>Cập nhật</button>}</>}>
      {some && <p>Mod tự thêm, save và cài đặt của bạn vẫn giữ nguyên.{(gamma || x) && " GAMMA và xrRazom cập nhật xong vẫn hoàn tác được."}</p>}

      {gamma && g && <div>
        <Option name="GAMMA" on={on.gamma} onChange={() => flip("gamma")}
          words={g.from === g.to ? `Bản ${g.to} đã mới nhất, nhưng có file cần tải lại.` : `Từ bản ${g.from} lên ${g.to}.`} />
        <Names names={g.newMods}>Thêm {g.newMods.length} mod</Names>
        <Names names={g.changedMods}>Đổi bản mới cho {g.changedMods.length} mod</Names>
        <Names names={g.mended}>Tải lại {g.mended.length} mod đang trống</Names>
        {g.files > 0 && <p className="names-plain">Thay {g.files} file lẻ</p>}
        <Names names={g.kept}>Giữ {g.kept.length} file bạn đã sửa</Names>
        <Names names={g.replaced}>Thay {g.replaced.length} file bạn đã sửa bằng bản mới</Names>
        <Names names={g.news}>Nhóm GAMMA ghi gì về bản này</Names>
        {blocked && <p className="notice bad">Mạng đang chặn ModDB, nơi để {g.fromModdb} file của bản này. Hãy bật VPN rồi bấm Thử lại, hoặc tắt GAMMA ở đây để cập nhật phần còn lại trước.</p>}
        {on.gamma && !blocked && g.fromModdb > 0 && <p className="notice">{g.fromModdb} file nằm trên ModDB. App sẽ mở cửa sổ ModDB và tải lần lượt từng file. Nếu trang hỏi có phải người không, hãy tích vào ô đó.</p>}
      </div>}

      {x && <div>
        <Option name="xrRazom" on={on.xrrazom} onChange={() => flip("xrrazom")}
          words={x.fresh ? `Chưa cài. Bản mới nhất là ${x.version}, cần có để chơi chung.`
            : x.ownBuild ? `App không nhận ra bản đang có trên máy. Bật lên thì app thay bằng bản ${x.version}.`
            : x.unsure ? `Bản ${x.old} trên máy không còn trên trang của tác giả, nên app không biết nó cũ hay mới hơn ${x.version}.`
            : x.old === x.version ? `File game đã là bản ${x.version}, nhưng mod đi kèm còn cũ hoặc thiếu file.`
            : `Từ bản ${x.old} lên ${x.version}.`} />
        <p className="names-plain">{x.fresh ? `Thêm ${x.files} file vào thư mục game và mod ${bare(x.modName)}` : x.files > 0 ? `Thay ${x.files} file trong thư mục game và mod ${bare(x.modName)}` : `Thay mod ${bare(x.modName)}`}</p>
        <Names names={x.edited}>{x.edited.length} file bạn đã sửa trong mod sẽ trở về bản của tác giả</Names>
        {x.over.map((o) => <Names key={o.name} names={o.files}>Mod {bare(o.name)} đang đè {o.files.length} file của bản mới</Names>)}
        {on.xrrazom && <>
          {x.off && <p className="notice">Mod {bare(x.modName)} đang tắt và vẫn tắt sau khi cập nhật. Muốn chơi chung thì bật nó lên.</p>}
          {x.over.length > 0 && <p className="notice">Mod đè lên có thể chưa hợp bản mới. Nếu game lỗi, hãy tắt mod đó thử trước.</p>}
          {((gamma && !on.gamma) || failed.has("gamma")) && <p className="notice bad">Tác giả xrRazom dặn cập nhật GAMMA trước, nếu không game có thể văng lúc tải.</p>}
          <p className="notice">Ai chơi chung cũng phải dùng bản {x.version}. Cập nhật xong, bấm Đồng bộ lên GitHub để anh em lấy theo.{apart.length > 0 && ` Đang dùng bản khác: ${apart.map((o) => `${o.name} (${o.xrrazom})`).join(", ")}.`}</p>
        </>}
      </div>}

      {app && <div>
        <Option name="Anh Em Zone Launcher" on={on.app} onChange={() => flip("app")} words={`Từ bản ${snapshot.app} lên ${app.version}. App tự đóng, cài rồi mở lại.`} />
        <Names names={app.notes}>Có gì mới</Names>
      </div>}

      {u.launcher?.new && <div className="notice"><div className="setting">
        <div>GAMMA Launcher có bản {u.launcher.new}, máy bạn là {u.launcher.here}. Không cần nó để chơi hay cập nhật ở đây. Muốn dùng thì tải tay từ trang của GAMMA.</div>
        <button onClick={props.onLauncher}>Mở trang</button>
      </div></div>}
      {u.troubles.map((t) => (
        <div key={t.what} className="notice bad">Chưa kiểm tra được {LABELS[t.what]}: {t.error.message}
          {t.error.detail && <details><summary>Chi tiết</summary>{t.error.detail}</details>}</div>
      ))}
      {fine && <p className="quiet">{fine[0]!.toUpperCase() + fine.slice(1)}{some ? " đã mới nhất." : "."}</p>}
    </Dialog>
  );
}
