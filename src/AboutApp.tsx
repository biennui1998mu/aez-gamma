import { ExternalLink } from "lucide-react";
import { useMemo, useState, type MouseEvent } from "react";
import { Dialog } from "./Dialog";
import { t } from "./lang";
import { Names } from "./Previews";
import type { Line, Page, Snapshot } from "./types";

/** What the author says over the radio: the first at once, the others one for each bolt thrown at the patch. */
const words = () => [
  t`Cài GAMMA bằng tay một lần là đủ khổ. Tôi làm app này để anh em bấm một nút là vào Zone, và vào cùng nhau.`,
  t`Ném bu lông trước rồi hẵng bước. Trong Zone là vậy, mà bấm nút lạ cũng vậy.`,
  t`Trúng rồi. Dị thường này tôi nuôi, không cắn đâu.`,
  t`Nhớ save trước khi thử mod mới. Có nút Hoàn tác, nhưng nó không cứu được save.`,
  t`Ném nữa là hết bu lông đấy.`,
  t`Hết bu lông rồi. Vào chơi đi, anh em đang chờ.`,
];

const thanks = (): [who: string, what: string][] => [
  ["GSC Game World", t`làm ra S.T.A.L.K.E.R.`],
  [t`Nhóm Anomaly`, t`bản game miễn phí mà mọi thứ ở đây dựa vào`],
  [t`Grok và nhóm G.A.M.M.A.`, t`gom mấy trăm mod và chỉnh cho chúng chạy chung`],
  ["Riabkov", t`xrRazom, nhờ nó mà vào chung được một Zone`],
  [t`Nhóm Mod Organizer 2`, t`usvfs, nạp mod mà không đụng vào file game`],
];

/** Everybody with a mod in the list, those with the most first. */
export function authorsOf(lines: Line[]): [author: string, mods: number][] {
  const count = new Map<string, number>();
  for (const { kind, author } of lines) if (kind === "mod" && author) count.set(author, (count.get(author) ?? 0) + 1);
  return [...count].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}

/** The sign of the app. The arcs turn once for every bolt that hits it. */
function Patch(props: { hits: number; onHit: () => void }) {
  const [at, setAt] = useState({ x: 0, y: 0 });
  const hit = (e: MouseEvent<HTMLButtonElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    // From the keyboard there is no place, so it lands in the middle.
    setAt(e.detail ? { x: e.clientX - box.left, y: e.clientY - box.top } : { x: box.width / 2, y: box.height / 2 });
    props.onHit();
  };
  return (
    <button className="patch" aria-label={t`Ném bu lông`} title={t`Ném bu lông`} onClick={hit}>
      <svg viewBox="0 0 1024 1024" aria-hidden="true">
        <g className="arcs" style={{ transform: `rotate(${props.hits * 360}deg)` }}>
          <path d="M512 170A342 342 0 0 1 846 440" />
          <path d="M808 683A342 342 0 0 1 420 841" />
          <path d="M216 683A342 342 0 0 1 275 266" />
        </g>
        <path className="way" d="M400 316L724 512L400 708Z" />
      </svg>
      {props.hits > 0 && <i key={props.hits} style={{ left: at.x, top: at.y }} />}
    </button>
  );
}

/** Who made this, as a contact in the PDA, and whom he has to thank. */
export function AboutApp(props: { snapshot: Snapshot; onClose: () => void; onPage: (page: Page) => void }) {
  const { snapshot, onPage } = props;
  const [hits, setHits] = useState(0);
  const said = words();
  const authors = useMemo(() => authorsOf(snapshot.lines), [snapshot.lines]);
  return (
    <Dialog title={t`Giới thiệu`} onClose={props.onClose}
      actions={<>
        <span className="quiet">{t`Bản ${snapshot.app}, mã nguồn mở theo GPL-3.0`}</span>
        <button onClick={() => onPage("issues")}>{t`Báo lỗi`}</button>
        <button onClick={() => onPage("source")}>{t`Mã nguồn`}</button>
        <button className="main" data-first onClick={props.onClose}>{t`Xong`}</button>
      </>}>
      <section className="contact">
        <Patch hits={hits} onHit={() => setHits(hits + 1)} />
        <div>
          <h3>Sơn</h3>
          <dl>
            <dt>{t`Phe`}</dt><dd>Anh Em Zone</dd>
            <dt>{t`Nghề`}</dt><dd>{t`Làm app này, gỡ rối mod cho anh em`}</dd>
            <dt>{t`Tần số`}</dt><dd><button className="link" onClick={() => onPage("author")}>github.com/biennui1998mu<ExternalLink size={12} /></button></dd>
          </dl>
        </div>
      </section>
      <p className="radio" role="status">{said[hits % said.length]}</p>
      <section className="thanks">
        <h3>{t`Không có họ thì không có app này`}</h3>
        <dl>{thanks().map(([who, what]) => <div key={who}><dt>{who}</dt><dd>{what}</dd></div>)}</dl>
        {authors.length > 0 && <Names names={authors.map(([author, mods]) => `${author} (${mods})`)}>{t`Và ${authors.length} tác giả có mod trong danh sách của bạn`}</Names>}
      </section>
      <p className="quiet">{t`App do người chơi làm, không thuộc GSC Game World hay nhóm G.A.M.M.A. Mod và game là của tác giả của chúng.`}</p>
    </Dialog>
  );
}
