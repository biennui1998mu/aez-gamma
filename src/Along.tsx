import type { Extras } from "./types";

export const EVERYTHING: Extras = { xrrazom: true, mcm: true, saves: true };
const NAMES: [keyof Extras, string][] = [["xrrazom", "xrRazom"], ["mcm", "Cài đặt MCM"], ["saves", "Save"]];

/** What goes along with a list. Only the parts that have something to say are shown. */
export function Along(props: { value: Extras; words: Partial<Record<keyof Extras, string>>; onChange: (value: Extras) => void }) {
  const { value, words } = props;
  return NAMES.filter(([key]) => words[key]).map(([key, name]) => (
    <button key={key} className="setting" role="switch" aria-checked={value[key]} onClick={() => props.onChange({ ...value, [key]: !value[key] })}>
      <div><h3>{name}</h3><p className="quiet">{words[key]}</p></div>
      <span className="switch"><i /></span>
    </button>
  ));
}

export function alongText(value: Extras): string {
  const names = NAMES.filter(([key]) => value[key]).map(([key, name]) => (key === "xrrazom" ? name : name.toLowerCase().replace("mcm", "MCM")));
  return names.length ? `Đẩy kèm ${names.join(", ")}` : "Chỉ đẩy list và mod";
}
