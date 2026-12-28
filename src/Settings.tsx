import { useEffect, useState } from "react";
import type { Api } from "./api";
import { Dialog } from "./Dialog";
import type { News, Snapshot } from "./types";
import { gammaName, size } from "./words";

const exeName = (exe: string) => exe.replace(/^bin\/Anomaly|\.exe$/gi, "").replace(/AVX$/i, " (AVX)");

export function Settings(props: {
  api: Api;
  snapshot: Snapshot;
  onClose: () => void;
  onFolder: () => void;
  onOptions: (exe: string | null, spacewar: boolean) => void;
  onGameSettings: () => void;
  onDeleteCopies: () => void;
  locked: boolean;
  news: News | null;
  onUpdate: () => void;
  onRepo: (repo: string) => Promise<boolean>;
}) {
  const { api, snapshot } = props;
  const [copies, setCopies] = useState<number | null>(null);
  const razom = snapshot.install?.xrrazom ?? props.news?.xrrazom?.here;
  const [sure, setSure] = useState(false);
  const [repo, setRepo] = useState(snapshot.repo);
  useEffect(() => {
    let stale = false;
    api.oldCopies().then((bytes) => !stale && setCopies(bytes), () => {});
    return () => void (stale = true);
  }, [api, snapshot]);
  return (
    <Dialog title="Cài đặt" onClose={props.onClose} actions={<button className="main" onClick={props.onClose}>Xong</button>}>
      <div className="setting">
        <div><h3>Thư mục</h3><p className="path" title={snapshot.install?.root}>{snapshot.install?.root ?? "Chưa chọn"}</p>
          {snapshot.install && <p className="path" title={snapshot.install.gameDir}>{snapshot.install.gameDir}</p>}</div>
        <button onClick={props.onFolder}>Chọn lại</button>
      </div>
      {snapshot.install && <>
        <div className="setting">
          <div><h3>Bản game khi bấm Chơi</h3><p className="quiet">Để "Theo game" thì app dùng bản đã chọn trong bảng đồ họa của Anomaly.</p></div>
          <select value={snapshot.exe ?? ""} onChange={(e) => props.onOptions(e.target.value || null, snapshot.spacewar)}>
            <option value="">Theo game</option>
            {snapshot.exes.map((exe) => <option key={exe} value={exe}>{exeName(exe)}</option>)}
          </select>
        </div>
        <div className="setting">
          <div><h3>Bảng đồ họa của Anomaly</h3><p className="quiet">Chỉnh DirectX, độ phân giải, bóng đổ.</p></div>
          <button onClick={props.onGameSettings}>Mở</button>
        </div>
        <button className="setting" role="switch" aria-checked={snapshot.spacewar} onClick={() => props.onOptions(snapshot.exe, !snapshot.spacewar)}>
          <div><h3>Hiện là Spacewar trên Steam</h3><p className="quiet">Cần bật để mời bạn chơi chung qua Steam.</p></div>
          <span className="switch"><i /></span>
        </button>
        <div className="setting">
          <div><h3>Phiên bản</h3>
            <p className="quiet">{gammaName(snapshot.install.gamma)}</p>
            <p className="quiet">{razom ? `xrRazom ${razom}` : props.news?.xrrazom ? (props.news.xrrazom.ownBuild ? "xrRazom không rõ bản" : "Chưa cài xrRazom") : "xrRazom chưa kiểm tra"}</p>
            {props.news?.launcher && <p className="quiet">GAMMA Launcher {props.news.launcher.here}{props.news.launcher.new && `, đã có bản ${props.news.launcher.new}`}</p>}
            <p className="quiet">Anh Em Zone Launcher {snapshot.app}</p></div>
          <button disabled={props.locked} onClick={props.onUpdate}>Kiểm tra</button>
        </div>
        <form className="setting" onSubmit={(e) => { e.preventDefault(); void props.onRepo(repo); }}>
          <label className="field grow"><h3>Repo mod chung</h3>
            <input value={repo} spellCheck={false} placeholder="ten/repo" onChange={(e) => setRepo(e.target.value)} /></label>
          <button type="submit" disabled={repo.trim() === snapshot.repo}>Đổi repo</button>
        </form>
        <div className="setting">
          <div><h3>Bản cũ của mod</h3>
            <p className="quiet">{copies === null ? "Đang tính" : copies === 0 ? "Không có bản cũ nào." : `${size(copies)}, giữ lại để hoàn tác.`}</p>
            {sure && <p className="notice bad">Xóa hẳn {size(copies ?? 0)}. Sau đó không hoàn tác được các lần gỡ và thay mod trước đây.</p>}</div>
          {!!copies && (sure
            ? <button className="danger" onClick={() => { setSure(false); props.onDeleteCopies(); }}>Xóa hẳn</button>
            : <button onClick={() => setSure(true)}>Dọn</button>)}
        </div>
      </>}
    </Dialog>
  );
}
