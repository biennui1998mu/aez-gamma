import { useEffect, useState } from "react";
import type { Api } from "./api";
import { Dialog } from "./Dialog";
import type { News, Snapshot } from "./types";
import { gammaName, size } from "./words";
import { LANGS, setLang, t, useLang, type Lang } from "./lang";

const exeName = (exe: string) => exe.replace(/^bin\/Anomaly|\.exe$/gi, "").replace(/AVX$/i, " (AVX)");

export function Settings(props: {
  api: Api;
  snapshot: Snapshot;
  onClose: () => void;
  onAbout: () => void;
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
  const lang = useLang();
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
    <Dialog title={t`Cài đặt`} onClose={props.onClose} actions={<button className="main" onClick={props.onClose}>{t`Xong`}</button>}>
      <label className="setting">
        <div><h3>{t`Ngôn ngữ (Language)`}</h3></div>
        <select value={lang} onChange={(e) => setLang(e.target.value as Lang)}>
          {LANGS.map(([value, name]) => <option key={value} value={value}>{name}</option>)}
        </select>
      </label>
      <div className="setting">
        <div><h3>{t`Thư mục`}</h3><p className="path" title={snapshot.install?.root}>{snapshot.install?.root ?? t`Chưa chọn`}</p>
          {snapshot.install && <p className="path" title={snapshot.install.gameDir}>{snapshot.install.gameDir}</p>}</div>
        <button onClick={props.onFolder}>{t`Chọn lại`}</button>
      </div>
      {snapshot.install && <>
        <div className="setting">
          <div><h3>{t`Bản game khi bấm Chơi`}</h3><p className="quiet">{t`Để "Theo game" thì app dùng bản đã chọn trong bảng đồ họa của Anomaly.`}</p></div>
          <select value={snapshot.exe ?? ""} onChange={(e) => props.onOptions(e.target.value || null, snapshot.spacewar)}>
            <option value="">{t`Theo game`}</option>
            {snapshot.exes.map((exe) => <option key={exe} value={exe}>{exeName(exe)}</option>)}
          </select>
        </div>
        <div className="setting">
          <div><h3>{t`Bảng đồ họa của Anomaly`}</h3><p className="quiet">{t`Chỉnh DirectX, độ phân giải, bóng đổ.`}</p></div>
          <button onClick={props.onGameSettings}>{t`Mở`}</button>
        </div>
        <button className="setting" role="switch" aria-checked={snapshot.spacewar} onClick={() => props.onOptions(snapshot.exe, !snapshot.spacewar)}>
          <div><h3>{t`Hiện là Spacewar trên Steam`}</h3><p className="quiet">{t`Cần bật để mời bạn chơi chung qua Steam.`}</p></div>
          <span className="switch"><i /></span>
        </button>
        <div className="setting">
          <div><h3>{t`Phiên bản`}</h3>
            <p className="quiet">{gammaName(snapshot.install.gamma)}</p>
            <p className="quiet">{razom ? `xrRazom ${razom}` : props.news?.xrrazom ? (props.news.xrrazom.ownBuild ? t`xrRazom không rõ bản` : t`Chưa cài xrRazom`) : t`xrRazom chưa kiểm tra`}</p>
            {props.news?.launcher && <p className="quiet">GAMMA Launcher {props.news.launcher.here}{props.news.launcher.new && t`, đã có bản ${props.news.launcher.new}`}</p>}
            <p className="quiet">Anh Em Zone Launcher {snapshot.app}</p></div>
          <button disabled={props.locked} onClick={props.onUpdate}>{t`Kiểm tra`}</button>
        </div>
        <form className="setting" onSubmit={(e) => { e.preventDefault(); void props.onRepo(repo); }}>
          <label className="field grow"><h3>{t`Repo mod chung`}</h3>
            <input value={repo} spellCheck={false} placeholder="ten/repo" onChange={(e) => setRepo(e.target.value)} /></label>
          <button type="submit" disabled={repo.trim() === snapshot.repo}>{t`Đổi repo`}</button>
        </form>
        <div className="setting">
          <div><h3>{t`Bản cũ của mod`}</h3>
            <p className="quiet">{copies === null ? t`Đang tính` : copies === 0 ? t`Không có bản cũ nào.` : t`${size(copies)}, giữ lại để hoàn tác.`}</p>
            {sure && <p className="notice bad">{t`Xóa hẳn ${size(copies ?? 0)}. Sau đó không hoàn tác được các lần gỡ và thay mod trước đây.`}</p>}</div>
          {!!copies && (sure
            ? <button className="danger" onClick={() => { setSure(false); props.onDeleteCopies(); }}>{t`Xóa hẳn`}</button>
            : <button onClick={() => setSure(true)}>{t`Dọn`}</button>)}
        </div>
      </>}
      <div className="setting">
        <div><h3>{t`Giới thiệu`}</h3><p className="quiet">{t`Ai làm app này, và nhờ những ai.`}</p></div>
        <button onClick={props.onAbout}>{t`Xem`}</button>
      </div>
    </Dialog>
  );
}
