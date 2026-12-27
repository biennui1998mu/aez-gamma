import { useState, type ReactNode } from "react";
import { Along, EVERYTHING } from "./Along";
import { Dialog } from "./Dialog";
import type { Extras, GammaUpdate, Left, TakePreview } from "./types";
import { ago, bare, size } from "./words";

/** A line that opens to show the names behind its number. */
function Names(props: { children: ReactNode; names: string[] }) {
  if (!props.names.length) return null;
  return (
    <details className="names">
      <summary>{props.children}</summary>
      <ul>{props.names.map((name, i) => <li key={i}>{bare(name)}</li>)}</ul>
    </details>
  );
}

export function PushDialog(props: { repo: string; before: Extras | null; first: boolean; onClose: () => void; onPush: (along: Extras) => void }) {
  const [along, setAlong] = useState(props.before ?? EVERYTHING);
  return (
    <Dialog title={props.first ? "Đẩy list lên lần đầu" : "Đẩy list lên GitHub"} onClose={props.onClose}
      actions={<><button onClick={props.onClose}>Thôi</button><button className="main" onClick={() => props.onPush(along)}>Đẩy lên</button></>}>
      <p>App đẩy thứ tự mod và file của các mod tự thêm đang bật lên repo {props.repo}, trong thư mục riêng của bạn. Mod có sẵn trong GAMMA không đẩy lên.</p>
      <Along value={along} onChange={setAlong} words={{
        xrrazom: "Máy khác tự tải đúng bản này từ trang của tác giả.",
        mcm: "Mọi lựa chọn trong menu cài đặt của các mod.",
        saves: "5 save mới nhất. File save có ghi Steam ID của bạn.",
      }} />
      <p className="notice">Ai mở được repo đều xem và tải được những thứ này, và lịch sử của repo giữ lại cả bản cũ.{props.first && " Lần đầu có thể mất khá lâu; dừng giữa chừng thì lần sau đẩy tiếp phần còn lại."}</p>
    </Dialog>
  );
}

export function TakeDialog(props: { preview: TakePreview; before: Extras | null; onClose: () => void; onTake: (along: Extras) => void }) {
  const p = props.preview;
  const [along, setAlong] = useState(props.before ?? EVERYTHING);
  const undoable = p.newMods.length + p.changedMods.length + p.on.length + p.off.length > 0 || p.order || (along.xrrazom && !!p.xrrazom) || (along.mcm && p.mcm);
  const bytes = p.downloadBytes + (along.xrrazom && p.xrrazom ? p.xrrazom.bytes : 0) + (along.saves ? p.savesBytes : 0);
  const otherGamma = p.gammaHere !== p.gammaThere;
  return (
    <Dialog title={`Lấy list của ${p.by}`} onClose={props.onClose}
      actions={p.nothing
        ? <button className="main" onClick={props.onClose}>Xong</button>
        : <><span className="quiet">{bytes ? `Tải ${size(bytes)}` : "Không phải tải gì"}</span>
          <button onClick={props.onClose}>Thôi</button><button className="main" onClick={() => props.onTake(along)}>Lấy list</button></>}>
      {p.nothing ? <p>List của bạn đã giống list này.</p> : <>
        <p>Danh sách mod của bạn sẽ giống máy {p.by} lúc đẩy lên ({ago(p.time)}).{undoable && " Lấy xong vẫn hoàn tác được."}</p>
        <div>
          <Names names={p.newMods}>Thêm {p.newMods.length} mod</Names>
          <Names names={p.changedMods}>Đổi file của {p.changedMods.length} mod</Names>
          <Names names={p.on}>Bật {p.on.length} mod</Names>
          <Names names={p.off}>Tắt {p.off.length} mod (không xóa)</Names>
          {p.order && <p className="names-plain">Sắp lại thứ tự</p>}
        </div>
        <Along value={along} onChange={setAlong} words={{
          xrrazom: p.xrrazom ? (p.xrrazom.files ? `${p.xrrazom.old && p.xrrazom.old !== p.xrrazom.version ? `Đổi từ bản ${p.xrrazom.old} sang ${p.xrrazom.version}` : `Dùng bản ${p.xrrazom.version}`}, thay ${p.xrrazom.files} file trong thư mục game. File lấy từ trang của tác giả.` : `Dùng chung mã game trên Steam với ${p.by} để mời được nhau.`) : undefined,
          mcm: p.mcm ? `Thay cài đặt của bạn bằng của ${p.by}. Hoàn tác được.` : undefined,
          saves: p.saves.length ? `Thêm ${p.saves.length} save: ${p.saves.join(", ")}. Save của bạn không bị đè, và hoàn tác list cũng không xóa save.` : undefined,
        }} />
      </>}
      {p.notes.map((note) => <p key={note} className="notice bad">{note}</p>)}
      {p.missing.length > 0 && (
        <div className="notice bad">Máy bạn thiếu {p.missing.length} mod GAMMA mà {p.by} đang dùng. {otherGamma ? "Hãy cập nhật GAMMA trước." : "Chúng sẽ bị bỏ qua."}
          <Names names={p.missing}>Xem tên</Names></div>
      )}
      {(otherGamma || p.differs.length > 0) && (
        <div className="notice">
          {otherGamma ? `Hai máy khác bản GAMMA: ${p.by} dùng ${p.gammaThere || "bản không rõ"}, bạn dùng ${p.gammaHere || "bản không rõ"}.` : "Vài mod GAMMA trên hai máy có cấu hình khác nhau."} Chơi chung có thể bị lệch.
          <Names names={p.differs}>{p.differs.length} mod khác cấu hình</Names>
        </div>
      )}
      {p.tooBig.length > 0 && <div className="notice">{p.tooBig.length} file quá 100 MB không lên được GitHub, phải xin {p.by} gửi riêng.<Names names={p.tooBig}>Xem tên</Names></div>}
    </Dialog>
  );
}

export function UpdateDialog(props: { update: GammaUpdate; onClose: () => void; onUpdate: () => void; onAgain: () => void }) {
  const { preview: p, reach } = props.update;
  const blocked = reach === "closed";
  if (p.nothing) {
    return (
      <Dialog title="GAMMA đã mới nhất" onClose={props.onClose} actions={<button className="main" onClick={props.onClose}>Xong</button>}>
        <p>Bạn đang dùng bản {p.to || p.from}.</p>
      </Dialog>
    );
  }
  return (
    <Dialog title={p.from === p.to ? "Sửa bản GAMMA đang cài" : "Cập nhật GAMMA"} onClose={props.onClose}
      actions={<><button onClick={props.onClose}>Để sau</button>
        {blocked ? <button className="main" onClick={props.onAgain}>Thử lại</button> : <button className="main" onClick={props.onUpdate}>Cập nhật</button>}</>}>
      <p>{p.from === p.to ? `Bản ${p.to}.` : `Từ bản ${p.from} lên ${p.to}.`} Mod tự thêm và mod bạn bật tắt vẫn giữ nguyên. Cập nhật xong vẫn hoàn tác được.</p>
      {blocked && <p className="notice bad">Mạng đang chặn ModDB, nơi để {p.fromModdb} file của bản này. Hãy bật VPN rồi bấm Thử lại.</p>}
      {!blocked && p.fromModdb > 0 && <p className="notice">{p.fromModdb} file nằm trên ModDB. App sẽ mở cửa sổ ModDB và tải lần lượt từng file. Nếu trang hỏi có phải người không, hãy tích vào ô đó.</p>}
      <div>
        <Names names={p.newMods}>Thêm {p.newMods.length} mod</Names>
        <Names names={p.changedMods}>Đổi bản mới cho {p.changedMods.length} mod</Names>
        <Names names={p.mended}>Tải lại {p.mended.length} mod đang trống</Names>
        {p.files > 0 && <p className="names-plain">Thay {p.files} file lẻ</p>}
        <Names names={p.kept}>Giữ {p.kept.length} file bạn đã sửa</Names>
        <Names names={p.replaced}>Thay {p.replaced.length} file bạn đã sửa bằng bản mới</Names>
        <Names names={p.news}>Nhóm GAMMA ghi gì về bản này</Names>
      </div>
    </Dialog>
  );
}

export function LeftDialog(props: { left: Left[]; onClose: () => void }) {
  return (
    <Dialog title={`Còn ${props.left.length} mod chưa cập nhật được`} onClose={props.onClose} actions={<button className="main" onClick={props.onClose}>Xong</button>}>
      <p>Phần còn lại đã cập nhật xong. Bấm Cập nhật GAMMA lần nữa để thử lại các mod này.</p>
      <ul className="plain">{props.left.map((l) => <li key={l.name}>{bare(l.name)}<p className="quiet">{l.why}</p></li>)}</ul>
    </Dialog>
  );
}

/** The folder on GitHub holds mods this PC does not have. */
export function GoneDialog(props: { names: string[]; others: string[]; onClose: () => void; onPush: () => void }) {
  return (
    <Dialog title={props.names.length ? `Bỏ ${props.names.length} mod khỏi GitHub?` : "Thay save và cài đặt trên GitHub?"} onClose={props.onClose}
      actions={<><button onClick={props.onClose}>Thôi</button><button className="main" onClick={props.onPush}>{props.names.length ? "Bỏ và đẩy lên" : "Thay và đẩy lên"}</button></>}>
      {props.names.length > 0 && <>
        <p>Thư mục của bạn trên GitHub đang có các mod này, nhưng máy này không có. Đẩy lên bây giờ thì chúng mất khỏi list.</p>
        <ul className="plain">{props.names.map((name) => <li key={name}>{bare(name)}</li>)}</ul>
      </>}
      {props.others.length > 0 && <>
        <p>Các thứ này do máy khác của bạn đẩy lên, hoặc máy này không còn. Đẩy lên bây giờ thì chúng bị thay hoặc bị xóa khỏi thư mục của bạn.</p>
        <ul className="plain">{props.others.map((name) => <li key={name}>{name}</li>)}</ul>
      </>}
      <p className="notice">Đang ở máy mới? Bấm Thôi, rồi Lấy list của chính bạn trước.</p>
    </Dialog>
  );
}
