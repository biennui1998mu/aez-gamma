import { useEffect, useLayoutEffect, useRef } from "react";

export interface MenuItem {
  text: string;
  /** Shown on the right, for the player who would rather use the keyboard. */
  hint?: string;
  off?: boolean;
  run: () => void;
}

/** What can be done with a row, where it was clicked. Hiding it gives the keyboard back to the list. The groups of items are kept apart by a line. */
export function Menu(props: { x: number; y: number; items: MenuItem[][]; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const { x, y, onClose } = props;
  useLayoutEffect(() => {
    const menu = ref.current!;
    menu.showPopover();
    const { width, height } = menu.getBoundingClientRect();
    menu.style.left = `${Math.max(8, Math.min(x, innerWidth - width - 8))}px`;
    menu.style.top = `${Math.max(8, Math.min(y, innerHeight - height - 8))}px`;
    menu.focus();
  }, [x, y]);
  // The browser closes it on Escape and on a click elsewhere, and says so.
  useEffect(() => {
    const menu = ref.current!;
    const closed = (e: Event) => (e as ToggleEvent).newState === "closed" && onClose();
    menu.addEventListener("toggle", closed);
    return () => menu.removeEventListener("toggle", closed);
  }, [onClose]);

  const onKey = (e: React.KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const all = [...ref.current!.querySelectorAll<HTMLElement>("button:not(:disabled)")];
    const at = all.indexOf(document.activeElement as HTMLElement);
    all[at < 0 ? (step > 0 ? 0 : all.length - 1) : (at + step + all.length) % all.length]?.focus();
  };
  return (
    <div ref={ref} popover="auto" className="menu" role="menu" tabIndex={-1} onKeyDown={onKey} onContextMenu={(e) => e.preventDefault()}>
      {props.items.filter((group) => group.length).map((group, i) => (
        <div key={i} role="group">
          {group.map((item) => (
            <button key={item.text} role="menuitem" disabled={item.off} onClick={() => { ref.current!.hidePopover(); onClose(); item.run(); }}>
              <span>{item.text}</span>{item.hint && <kbd>{item.hint}</kbd>}
            </button>
          ))}
        </div>
      ))}
    </div>
  );
}
