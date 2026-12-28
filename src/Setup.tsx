import { Check, ExternalLink } from "lucide-react";
import type { ReactNode } from "react";
import { Log, type LogLine } from "./Log";
import type { Page, Problem, SetupLook, WindowsPart } from "./types";
import { size } from "./words";
import { say, t } from "./lang";

export const PARTS: Record<WindowsPart, string> = { visual_c: "Visual C++", direct_x: "DirectX" };

type Part = "tools" | "windows" | "game" | "gamma";

/** Which row a step of the log belongs to. */
export function partOf(step: string | undefined): Part | null {
  if (!step) return null;
  if (step.includes("công cụ")) return "tools";
  if (step.includes("Microsoft")) return "windows";
  if (step.includes("Anomaly")) return "game";
  return step.includes("ModDB") ? null : "gamma";
}

/** What is still to come over the net, in bytes. */
export function toFetch(look: SetupLook): number {
  const [done, all] = look.mods ?? [0, 1];
  return (look.tools ? 0 : 0.3e9) + (look.game === "wanted" ? 9.7e9 : 0) + 36e9 * (1 - done / all);
}

/** From nothing to a playable game: what is there, what will be fetched, and where to say "I have that". */
export function Setup(props: {
  look: SetupLook | null;
  /** The title of the running step. */
  step: string | undefined;
  working: boolean;
  problem: Problem | null;
  log: LogLine[];
  onPlace: () => void;
  onAnomaly: (from: "file" | "folder" | "net") => void;
  onPage: (page: Page) => void;
}) {
  const { look, working, onPage } = props;
  if (!look) return <main className="setup"><p className="nothing">{t`Đang xem máy có gì rồi`}</p></main>;
  const now = working ? partOf(props.step) : null;
  const link = (page: Page, text = t`Trang tải`) => <button className="link quiet" onClick={() => onPage(page)}>{text}<ExternalLink size={12} /></button>;
  const drive = look.root.slice(0, 2);
  const [done, all] = look.mods ?? [0, 0];
  return (
    <main className="setup">
      <div className="steps">
        <Step title={t`Nơi cài`} state={look.problem ? "bad" : "done"}
          text={(look.problem && say(look.problem.message)) ?? t`${look.root}. Ổ ${drive} còn ${size(look.free ?? 0)}, cần thêm ${size(look.need)}.`}>
          <button disabled={working} onClick={props.onPlace}>{t`Đổi chỗ`}</button>
        </Step>
        <Step title={t`Công cụ`} state={now === "tools" ? "now" : look.tools ? "done" : "todo"}
          text={look.tools ? t`Đã có Git, 7-Zip và Mod Organizer.` : t`Git, 7-Zip và Mod Organizer. App tự tải, 0,3 GB.`}>
          {!look.tools && link("organizer")}
        </Step>
        <Step title={t`Thư viện của Windows`} state={now === "windows" ? "now" : look.windows.length ? "todo" : "done"}
          text={look.windows.length ? t`Thiếu ${look.windows.map((p) => PARTS[p]).join(t` và `)}. App tải từ Microsoft; Windows hỏi thì chọn Có.` : t`Đã có Visual C++ và DirectX.`}>
          {look.windows[0] && link(look.windows[0])}
        </Step>
        <Step title="Anomaly 1.5.3" state={now === "game" ? "now" : look.game === "here" ? "done" : "todo"}
          text={look.game === "here" ? t`Dùng bản ở ${look.gameDir}.` : look.game === "archive" ? t`Dùng file ${look.archive}.` : t`App tự tải từ ModDB, 9,7 GB.`}>
          {look.game === "wanted" ? <>
            {link("anomaly")}
            <button disabled={working} onClick={() => props.onAnomaly("file")}>{t`Đã có file`}</button>
            <button disabled={working} onClick={() => props.onAnomaly("folder")}>{t`Đã có thư mục`}</button>
          </> : <button disabled={working} onClick={() => props.onAnomaly("net")}>{t`Tải bản sạch`}</button>}
        </Step>
        <Step title={t`GAMMA và các mod`} state={now === "gamma" ? "now" : "todo"}
          text={all ? t`Đã lắp ${done} trên ${all} mod.` : t`App tự tải từ GitHub và ModDB, khoảng 36 GB.`}>
          {link("gamma", t`Hướng dẫn gốc`)}
        </Step>
      </div>
      {working ? <Log lines={props.log} /> : (
        <div className="guide">
          {props.problem && <div className="notice bad">{props.problem.message}{props.problem.detail && <details><summary>{t`Chi tiết`}</summary>{props.problem.detail}</details>}</div>}
          <h3>{look.begun ? t`Bấm Cài tiếp, app làm nốt phần còn lại` : t`Bấm Cài rồi để máy chạy`}</h3>
          <p>{t`Còn tải khoảng ${size(toFetch(look))} từ trang của chính tác giả, nên mất vài giờ. Trong lúc đó app giữ cho máy không ngủ.`}</p>
          <p>{t`Một cửa sổ ModDB sẽ mở ra và tự tải từng file. Trang hỏi có phải người không thì bạn tích vào. Đừng đóng cửa sổ đó.`}</p>
          <p>{t`Nhà mạng chặn ModDB thì bật VPN trước khi bấm.`}</p>
          <p>{t`Dừng, tắt app hay mất điện đều được, mở lại rồi bấm Cài tiếp.`}{look.game === "wanted" && t` Riêng file Anomaly, đang tải mà dừng thì tải lại từ đầu.`}</p>
          <h3>{t`Đã tải sẵn gì rồi`}</h3>
          <p>{t`Chọn ở từng hàng bên cạnh, hoặc kéo file hay thư mục Anomaly vào đây. File mod tải bằng tay thì bỏ vào ${look.root}\\downloads.`}</p>
        </div>
      )}
    </main>
  );
}

function Step(props: { title: string; text: string; state: "done" | "now" | "todo" | "bad"; children?: ReactNode }) {
  const { state } = props;
  return (
    <section className="step" data-state={state} aria-current={state === "now" ? "step" : undefined}>
      <span className="mark" role="img" aria-label={{ done: t`Xong`, now: t`Đang làm`, todo: t`Chưa có`, bad: t`Chưa được` }[state]}>{state === "done" && <Check size={12} strokeWidth={3} />}</span>
      <div>
        <h3>{props.title}</h3>
        <p className="quiet">{props.text}</p>
      </div>
      {props.children && <div className="buttons">{props.children}</div>}
    </section>
  );
}
