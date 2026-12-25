import type { ReactNode } from "react";
import { Dialog } from "./Dialog";
import type { GammaUpdate, Left, TakePreview } from "./types";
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

export function TakeDialog(props: { preview: TakePreview; onClose: () => void; onTake: () => void }) {
  const p = props.preview;
  const otherGamma = p.gammaHere !== p.gammaThere;
  return (
    <Dialog title={`Lấy list của ${p.by}`} onClose={props.onClose}
      actions={p.nothing
        ? <button className="main" onClick={props.onClose}>Xong</button>
        : <><span className="quiet">{p.downloadBytes ? `Tải ${size(p.downloadBytes)}` : "Không phải tải gì"}</span>
          <button onClick={props.onClose}>Thôi</button><button className="main" onClick={props.onTake}>Lấy list</button></>}>
      {p.nothing ? <p>List của bạn đã giống list này.</p> : <>
        <p>Danh sách mod của bạn sẽ giống máy {p.by} lúc đẩy lên ({ago(p.time)}). Lấy xong vẫn hoàn tác được.</p>
        <div>
          <Names names={p.newMods}>Thêm {p.newMods.length} mod</Names>
          <Names names={p.changedMods}>Đổi file của {p.changedMods.length} mod</Names>
          <Names names={p.on}>Bật {p.on.length} mod</Names>
          <Names names={p.off}>Tắt {p.off.length} mod (không xóa)</Names>
          {p.order && <p className="names-plain">Sắp lại thứ tự</p>}
        </div>
      </>}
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
export function GoneDialog(props: { names: string[]; onClose: () => void; onPush: () => void }) {
  return (
    <Dialog title={`Bỏ ${props.names.length} mod khỏi GitHub?`} onClose={props.onClose}
      actions={<><button onClick={props.onClose}>Thôi</button><button className="main" onClick={props.onPush}>Bỏ và đẩy lên</button></>}>
      <p>Thư mục của bạn trên GitHub đang có các mod này, nhưng máy này không có. Đẩy lên bây giờ thì chúng mất khỏi list.</p>
      <ul className="plain">{props.names.map((name) => <li key={name}>{bare(name)}</li>)}</ul>
      <p className="notice">Đang ở máy mới? Bấm Thôi, rồi Lấy list của chính bạn trước.</p>
    </Dialog>
  );
}
