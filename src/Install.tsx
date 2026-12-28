import { Check } from "lucide-react";
import { useEffect, useState } from "react";
import type { Api } from "./api";
import { Dialog } from "./Dialog";
import type { Choice, GroupKind, PackageView, Problem } from "./types";

const HINT: Record<GroupKind, string> = {
  exactly_one: "Chọn một",
  at_most_one: "Chọn một hoặc bỏ qua",
  at_least_one: "Chọn ít nhất một",
  all: "Cài tất cả",
  any: "Chọn bao nhiêu cũng được",
};

function Picture(props: { api: Api; path: string | null }) {
  const { api, path } = props;
  const [shown, setShown] = useState<{ path: string; data: string | null } | null>(null);
  useEffect(() => {
    if (!path) return;
    let stale = false;
    api.picture(path).then((data) => !stale && setShown({ path, data }), () => {});
    return () => void (stale = true);
  }, [api, path]);
  const data = shown && shown.path === path ? shown.data : null;
  return data ? <img src={data} alt="" /> : null;
}

/** Asks only what the archive leaves open: the author's questions, the folders, and which copy to replace. */
export function Install(props: {
  api: Api;
  start: PackageView;
  problem?: Problem;
  onDone: (name: string, over: string | null) => Promise<Problem | null>;
  onCancel: () => void;
}) {
  const { api } = props;
  const [view, setView] = useState(props.start);
  const [page, setPage] = useState(0);
  const [name, setName] = useState(view.name);
  const [over, setOver] = useState<string | null>(view.older[0] ?? null);
  const [looked, setLooked] = useState<Choice | null>(null);
  const [problem, setProblem] = useState<Problem | null>(props.problem ?? null);
  const [working, setWorking] = useState(false);

  const steps = view.questions?.steps ?? [];
  const step = steps[page];
  const picking = !!view.parts && (view.parts.length > 1 || !view.parts[0]?.picked);
  const mending = over !== null && view.broken.includes(over);
  const nothing = !!view.parts && !view.parts.some((p) => p.picked);

  const pick = async (job: Promise<PackageView>) => {
    try {
      const next = await job;
      // Which mod this is for was settled at the start, and may be known to the page alone.
      setView((old) => ({ ...next, older: old.older, again: old.again }));
    } catch (e) {
      setProblem(e as Problem);
    }
  };
  const finish = async () => {
    setWorking(true);
    setProblem(await props.onDone(name, over));
    setWorking(false);
  };

  if (step) {
    const focus = looked ?? step.groups.flatMap((g) => g.choices).find((c) => c.picked) ?? step.groups[0]?.choices[0] ?? null;
    return (
      <Dialog wide title={view.questions!.name || view.name} onClose={props.onCancel}
        actions={<>
          <span className="quiet">{steps.length > 1 && `Bước ${page + 1} trên ${steps.length}`}</span>
          <button onClick={props.onCancel}>Thôi</button>
          {page > 0 && <button onClick={() => { setPage(page - 1); setLooked(null); }}>Quay lại</button>}
          <button className="main" onClick={() => { setPage(page + 1); setLooked(null); }}>Tiếp</button>
        </>}>
        <div className="questions">
          <div className="choices">
            {step.groups.map((group, g) => (
              <fieldset key={`${step.index}-${g}`}>
                <legend>{group.name || step.name}<span className="quiet">{HINT[group.kind]}</span></legend>
                {group.choices.map((choice, c) => {
                  const fixed = choice.kind === "required" || choice.kind === "not_usable" || group.kind === "all";
                  const single = group.kind === "exactly_one" || group.kind === "at_most_one";
                  return (
                    <button key={c} className="choice" data-first={choice.picked || undefined} role={single ? "radio" : "checkbox"} aria-checked={choice.picked} aria-disabled={fixed}
                      onPointerEnter={() => setLooked(choice)} onFocus={() => setLooked(choice)}
                      onClick={() => !fixed && void pick(api.pickOption(step.index, g, c))}>
                      <span className={single ? "mark round" : "mark"}>{choice.picked && (single ? <i /> : <Check size={12} strokeWidth={3} />)}</span>
                      <span>{choice.name}{choice.kind === "not_usable" && <span className="quiet"> không dùng được với bản này</span>}</span>
                    </button>
                  );
                })}
              </fieldset>
            ))}
          </div>
          <div className="about">
            <Picture api={api} path={focus?.image ?? view.questions!.image} />
            {focus && <><h3>{focus.name}</h3><p>{focus.description || "Tác giả không ghi mô tả."}</p></>}
          </div>
        </div>
      </Dialog>
    );
  }

  return (
    <Dialog title={mending ? "Lấp mod trống" : over ? "Thay bản cũ" : "Cài mod"} onClose={working ? undefined : props.onCancel}
      actions={<>
        {steps.length > 0 && <button disabled={working} onClick={() => setPage(steps.length - 1)}>Quay lại</button>}
        <button disabled={working} onClick={props.onCancel}>Thôi</button>
        <button className="main" disabled={working || nothing || (!over && !name.trim())} onClick={() => void finish()}>
          {working ? "Đang cài" : over && !mending ? "Thay" : "Cài"}
        </button>
      </>}>
      {picking && (
        <fieldset>
          <legend>File này có nhiều phần<span className="quiet">Phần dưới đè phần trên</span></legend>
          {view.parts!.map((part, i) => (
            <button key={part.path} className="choice" role="checkbox" aria-checked={part.picked} onClick={() => void pick(api.pickPart(i, !part.picked))}>
              <span className="mark">{part.picked && <Check size={12} strokeWidth={3} />}</span>
              <span className="grow">{part.path || "Phần chính"}</span>
              <span className="quiet">{part.files} file</span>
            </button>
          ))}
        </fieldset>
      )}
      {view.older.length + view.broken.length > 0 && (
        <fieldset>
          <legend>{view.older.length ? "Máy đang có mod này rồi" : "Có mod đang trống. File này là của mod nào?"}</legend>
          {view.older.map((old) => (
            <button key={old} className="choice" role="radio" aria-checked={over === old} onClick={() => setOver(old)}>
              <span className="mark round">{over === old && <i />}</span><span>Thay "{old}"</span>
            </button>
          ))}
          <button className="choice" role="radio" aria-checked={!over} onClick={() => setOver(null)}>
            <span className="mark round">{!over && <i />}</span><span>Cài thành mod riêng</span>
          </button>
          {view.broken.filter((name) => !view.older.includes(name)).map((name) => (
            <button key={name} className="choice" role="radio" aria-checked={over === name} onClick={() => setOver(name)}>
              <span className="mark round">{over === name && <i />}</span><span>Lấp vào "{name}" đang trống</span>
            </button>
          ))}
        </fieldset>
      )}
      {over ? <p className="quiet">{mending ? "Mod giữ nguyên vị trí trong danh sách." : "Mod giữ nguyên vị trí. Bản cũ được cất lại để hoàn tác."}</p> : (
        <label className="field">Tên mod<input value={name} maxLength={120} onChange={(e) => setName(e.target.value)} /></label>
      )}
      {view.again && over === view.older[0] && <p className="notice">{view.again}</p>}
      {view.notes.map((note) => <p key={note} className="notice">{note}</p>)}
      {problem && <p className="notice bad" role="alert">{problem.message}</p>}
    </Dialog>
  );
}
