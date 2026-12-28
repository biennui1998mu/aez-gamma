import type { Extras } from "./types";

export const EVERYTHING: Extras = { xrrazom: true, mcm: true, saves: true };
const NAMES: [keyof Extras, string][] = [["xrrazom", "xrRazom"], ["mcm", "Cài đặt MCM"], ["saves", "Save"]];

/** One part of a job the player can leave out, and what happens with it. */
export function Option(props: { name: string; words: string; on: boolean; onChange: () => void }) {
  return (
    <button className="setting" role="switch" aria-checked={props.on} onClick={props.onChange}>
      <div><h3>{props.name}</h3><p className="quiet">{props.words}</p></div>
      <span className="switch"><i /></span>
    </button>
  );
}

/** What goes along with a list. Only the parts that have something to say are shown. */
export function Along(props: { value: Extras; words: Partial<Record<keyof Extras, string>>; onChange: (value: Extras) => void }) {
  const { value, words } = props;
  return NAMES.filter(([key]) => words[key]).map(([key, name]) => (
    <Option key={key} name={name} words={words[key]!} on={value[key]} onChange={() => props.onChange({ ...value, [key]: !value[key] })} />
  ));
}

export function alongText(value: Extras): string {
  const names = NAMES.filter(([key]) => value[key]).map(([key, name]) => (key === "xrrazom" ? name : name.toLowerCase().replace("mcm", "MCM")));
  return names.length ? `Đẩy kèm ${names.join(", ")}` : "Chỉ đẩy list và mod";
}
