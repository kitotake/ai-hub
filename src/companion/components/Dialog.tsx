import { useEffect, useId, useRef, useState, type ReactNode } from "react";

/** Modal dialog: labelled, closed by Escape, focus moves in and returns to the opener. */
export function Dialog({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  const titleId = useId();
  const box = useRef<HTMLDivElement>(null);
  // The latest `onClose`, without re-running the focus logic on every parent render.
  const close = useRef(onClose);
  close.current = onClose;
  // Read during the first render, i.e. before the commit: an `autoFocus` field inside the dialog would otherwise
  // already hold the focus when an effect runs, and the real opener would be lost.
  const [opener] = useState(() => document.activeElement as HTMLElement | null);

  useEffect(() => {
    const first = box.current?.querySelector<HTMLElement>("input, textarea, select, button:not([data-close])");
    (first ?? box.current)?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") close.current();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      opener?.focus?.();
    };
  }, [opener]);

  return (
    <div className="cp-scrim" onMouseDown={(e) => e.target === e.currentTarget && close.current()}>
      <div className="cp-dialog" role="dialog" aria-modal="true" aria-labelledby={titleId} ref={box} tabIndex={-1}>
        <h2 id={titleId}>{title}</h2>
        {children}
      </div>
    </div>
  );
}
