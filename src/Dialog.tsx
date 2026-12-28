import { useEffect, useRef, type ReactNode } from "react";

/** The one kind of dialog. The browser keeps the focus inside and handles Escape. */
export function Dialog(props: { title: string; wide?: boolean; onClose?: () => void; children: ReactNode; actions?: ReactNode; progress?: number | null }) {
  const ref = useRef<HTMLDialogElement>(null);
  const { onClose } = props;
  useEffect(() => {
    const dialog = ref.current!;
    if (!dialog.open) dialog.showModal();
    dialog.querySelector<HTMLElement>("[data-first]")?.focus();
    return () => dialog.close();
  }, []);
  return (
    <dialog
      ref={ref}
      className={props.wide ? "dialog wide" : "dialog"}
      onCancel={(e) => {
        e.preventDefault();
        onClose?.();
      }}
      // The browser lets a second Escape through whatever onCancel says.
      onClose={() => {
        if (!ref.current || ref.current.open) return;
        if (onClose) onClose();
        else ref.current.showModal();
      }}
    >
      <h2>{props.title}</h2>
      <div className="dialog-body">{props.children}</div>
      {props.actions && <footer>{props.actions}</footer>}
      {props.progress != null && <div className="dialog-fill" style={{ transform: `scaleX(${props.progress / 100})` }} />}
    </dialog>
  );
}
