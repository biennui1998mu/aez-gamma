import { useState, type ReactNode } from "react";
import { Along, EVERYTHING } from "./Along";
import { Dialog } from "./Dialog";
import type { Extras, Left, TakePreview } from "./types";
import { ago, bare, size } from "./words";
import { say, t } from "./lang";

/** A line that opens to show the names behind its number. */
export function Names(props: { children: ReactNode; names: string[] }) {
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
    <Dialog title={props.first ? t`Đẩy list lên lần đầu` : t`Đẩy list lên GitHub`} onClose={props.onClose}
      actions={<><button onClick={props.onClose}>{t`Thôi`}</button><button className="main" onClick={() => props.onPush(along)}>{t`Đẩy lên`}</button></>}>
      <p>{t`App đẩy thứ tự mod và file của các mod tự thêm đang bật lên repo ${props.repo}, trong thư mục riêng của bạn. Mod có sẵn trong GAMMA không đẩy lên.`}</p>
      <Along value={along} onChange={setAlong} words={{
        xrrazom: t`Máy khác tự tải đúng bản này từ trang của tác giả.`,
        mcm: t`Mọi lựa chọn trong menu cài đặt của các mod.`,
        saves: t`5 save mới nhất. File save có ghi Steam ID của bạn.`,
      }} />
      <p className="notice">{t`Ai mở được repo đều xem và tải được những thứ này, và lịch sử của repo giữ lại cả bản cũ.`}{props.first && t` Lần đầu có thể mất khá lâu; dừng giữa chừng thì lần sau đẩy tiếp phần còn lại.`}</p>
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
    <Dialog title={t`Lấy list của ${p.by}`} onClose={props.onClose}
      actions={p.nothing
        ? <button className="main" onClick={props.onClose}>{t`Xong`}</button>
        : <><span className="quiet">{bytes ? t`Tải ${size(bytes)}` : t`Không phải tải gì`}</span>
          <button onClick={props.onClose}>{t`Thôi`}</button><button className="main" onClick={() => props.onTake(along)}>{t`Lấy list`}</button></>}>
      {p.nothing ? <p>{t`List của bạn đã giống list này.`}</p> : <>
        <p>{t`Danh sách mod của bạn sẽ giống máy ${p.by} lúc đẩy lên (${ago(p.time)}).`}{undoable && t` Lấy xong vẫn hoàn tác được.`}</p>
        <div>
          <Names names={p.newMods}>{t`Thêm ${p.newMods.length} mod`}</Names>
          <Names names={p.changedMods}>{t`Đổi file của ${p.changedMods.length} mod`}</Names>
          <Names names={p.on}>{t`Bật ${p.on.length} mod`}</Names>
          <Names names={p.off}>{t`Tắt ${p.off.length} mod (không xóa)`}</Names>
          {p.order && <p className="names-plain">{t`Sắp lại thứ tự`}</p>}
        </div>
        <Along value={along} onChange={setAlong} words={{
          xrrazom: p.xrrazom ? (p.xrrazom.files ? t`${p.xrrazom.old && p.xrrazom.old !== p.xrrazom.version ? t`Đổi từ bản ${p.xrrazom.old} sang ${p.xrrazom.version}` : t`Dùng bản ${p.xrrazom.version}`}, thay ${p.xrrazom.files} file trong thư mục game. File lấy từ trang của tác giả.` : t`Dùng chung mã game trên Steam với ${p.by} để mời được nhau.`) : undefined,
          mcm: p.mcm ? t`Thay cài đặt của bạn bằng của ${p.by}. Hoàn tác được.` : undefined,
          saves: p.saves.length ? t`Thêm ${p.saves.length} save: ${p.saves.join(", ")}. Save của bạn không bị đè, và hoàn tác list cũng không xóa save.` : undefined,
        }} />
      </>}
      {p.notes.map((note) => <p key={note} className="notice bad">{say(note)}</p>)}
      {p.missing.length > 0 && (
        <div className="notice bad">{t`Máy bạn thiếu ${p.missing.length} mod GAMMA mà ${p.by} đang dùng. ${otherGamma ? t`Hãy cập nhật GAMMA trước.` : t`Chúng sẽ bị bỏ qua.`}`}
          <Names names={p.missing}>{t`Xem tên`}</Names></div>
      )}
      {(otherGamma || p.differs.length > 0) && (
        <div className="notice">
          {t`${otherGamma ? t`Hai máy khác bản GAMMA: ${p.by} dùng ${p.gammaThere || t`bản không rõ`}, bạn dùng ${p.gammaHere || t`bản không rõ`}.` : t`Vài mod GAMMA trên hai máy có cấu hình khác nhau.`} Chơi chung có thể bị lệch.`}
          <Names names={p.differs}>{t`${p.differs.length} mod khác cấu hình`}</Names>
        </div>
      )}
      {p.tooBig.length > 0 && <div className="notice">{t`${p.tooBig.length} file quá 100 MB không lên được GitHub, phải xin ${p.by} gửi riêng.`}<Names names={p.tooBig}>{t`Xem tên`}</Names></div>}
    </Dialog>
  );
}

export function LeftDialog(props: { left: Left[]; onClose: () => void }) {
  return (
    <Dialog title={t`Còn ${props.left.length} mod chưa cập nhật được`} onClose={props.onClose} actions={<button className="main" onClick={props.onClose}>{t`Xong`}</button>}>
      <p>{t`Phần còn lại đã cập nhật xong. Bấm Cập nhật lần nữa để thử lại các mod này.`}</p>
      <ul className="plain">{props.left.map((l) => <li key={l.name}>{bare(l.name)}<p className="quiet">{say(l.why)}</p></li>)}</ul>
    </Dialog>
  );
}

/** The folder on GitHub holds mods this PC does not have. */
export function GoneDialog(props: { names: string[]; others: string[]; onClose: () => void; onPush: () => void }) {
  return (
    <Dialog title={props.names.length ? t`Bỏ ${props.names.length} mod khỏi GitHub?` : t`Thay save và cài đặt trên GitHub?`} onClose={props.onClose}
      actions={<><button onClick={props.onClose}>{t`Thôi`}</button><button className="main" onClick={props.onPush}>{props.names.length ? t`Bỏ và đẩy lên` : t`Thay và đẩy lên`}</button></>}>
      {props.names.length > 0 && <>
        <p>{t`Thư mục của bạn trên GitHub đang có các mod này, nhưng máy này không có. Đẩy lên bây giờ thì chúng mất khỏi list.`}</p>
        <ul className="plain">{props.names.map((name) => <li key={name}>{bare(name)}</li>)}</ul>
      </>}
      {props.others.length > 0 && <>
        <p>{t`Các thứ này do máy khác của bạn đẩy lên, hoặc máy này không còn. Đẩy lên bây giờ thì chúng bị thay hoặc bị xóa khỏi thư mục của bạn.`}</p>
        <ul className="plain">{props.others.map((name) => <li key={name}>{say(name)}</li>)}</ul>
      </>}
      <p className="notice">{t`Đang ở máy mới? Bấm Thôi, rồi Lấy list của chính bạn trước.`}</p>
    </Dialog>
  );
}
