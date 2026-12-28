import { ChevronLeft, ChevronRight, ExternalLink } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Api } from "./api";
import { Dialog } from "./Dialog";
import type { About, Line } from "./types";
import { siteOf } from "./words";
import { t } from "./lang";

const NOTHING: About = { text: null, pictures: [], page: null, archive: null, same: false };
/** Arrowing through the list should not read a mod at every stop. */
const PAUSE = 120;

/** What the mod's files say, filled up with its README on GitHub. Null while nothing is known yet.
 * Any change of the list may have brought other files. What is shown stays until there is something new. */
export function useAbout(api: Api, name: string | null, lines: Line[]): About | null {
  const [found, setFound] = useState<{ name: string; about: About } | null>(null);
  useEffect(() => {
    if (!name) return;
    let stale = false;
    const timer = setTimeout(async () => {
      const here = (await api.about(name, false).catch(() => null)) ?? NOTHING;
      if (stale) return;
      const ask = !(here.text && here.pictures.length) && siteOf(here.page) === "GitHub";
      setFound((old) => (ask && old?.name === name ? old : { name, about: here }));
      if (!ask) return;
      const there = await api.about(name, true).catch(() => null);
      if (!stale) setFound({ name, about: { ...here, text: here.text ?? there?.text ?? null, pictures: here.pictures.length ? here.pictures : there?.pictures ?? [] } });
    }, PAUSE);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [api, name, lines]);
  return found && found.name === name ? found.about : null;
}

/** The pictures one at a time. One that cannot be shown is passed over. */
function Pictures(props: { api: Api; name: string; paths: string[] }) {
  const { api, name } = props;
  const [broken, setBroken] = useState<ReadonlySet<string>>(new Set());
  const [at, setAt] = useState(0);
  const [large, setLarge] = useState(false);
  const [shown, setShown] = useState<{ path: string; src: string } | null>(null);
  const paths = props.paths.filter((p) => !broken.has(p));
  const place = Math.min(at, paths.length - 1);
  const path = paths[place];
  const drop = (gone: string) => setBroken((old) => new Set(old).add(gone));
  useEffect(() => {
    if (!path) return;
    if (path.startsWith("https://")) return setShown({ path, src: path });
    let stale = false;
    api.modPicture(name, path).then((src) => !stale && (src ? setShown({ path, src }) : drop(path)), () => !stale && drop(path));
    return () => void (stale = true);
  }, [api, name, path]);
  if (!path) return null;
  const step = (by: number) => setAt((place + by + paths.length) % paths.length);
  const picture = shown?.path === path && <img src={shown.src} alt="" onError={() => drop(path)} />;
  const turn = paths.length > 1 && (
    <div className="turn">
      <button className="icon small" aria-label={t`Ảnh trước`} title={t`Ảnh trước`} onClick={() => step(-1)}><ChevronLeft size={14} /></button>
      <span className="quiet">{place + 1}/{paths.length}</span>
      <button className="icon small" aria-label={t`Ảnh sau`} title={t`Ảnh sau`} onClick={() => step(1)}><ChevronRight size={14} /></button>
    </div>
  );
  return (
    <div className="pictures">
      <button className="frame" aria-label={t`Xem ảnh lớn`} title={t`Xem ảnh lớn`} onClick={() => setLarge(true)}>{picture}</button>
      {turn}
      {large && <Dialog wide title={t`Ảnh ${place + 1} trên ${paths.length}`} onClose={() => setLarge(false)}
        actions={<>{turn}<button data-first onClick={() => setLarge(false)}>{t`Đóng`}</button></>}><div className="large">{picture}</div></Dialog>}
    </div>
  );
}

function Words(props: { text: string }) {
  const ref = useRef<HTMLParagraphElement>(null);
  const [all, setAll] = useState(false);
  const [cut, setCut] = useState(false);
  useLayoutEffect(() => setCut(ref.current!.scrollHeight > ref.current!.clientHeight + 1), []);
  return (
    <div className="words">
      <p ref={ref} className={all ? undefined : "short"}>{props.text}</p>
      {cut && <button className="link" onClick={() => setAll(!all)}>{all ? t`Thu gọn` : t`Xem hết`}</button>}
    </div>
  );
}

export function AboutMod(props: { api: Api; name: string; about: About; onPage: () => void }) {
  const { api, name, about } = props;
  const site = siteOf(about.page);
  return (
    <>
      {about.pictures.length > 0 && <Pictures key={about.pictures.join()} api={api} name={name} paths={about.pictures} />}
      {about.text && <Words key={about.text} text={about.text} />}
      {site && <button className="link page" onClick={props.onPage}><ExternalLink size={12} />{site === "web" ? t`Mở trang mod` : t`Xem trên ${site}`}</button>}
    </>
  );
}
