import { useEffect, useRef } from "react";

export type Say = { title: string; body?: React.ReactNode; buttons: { label: string; go?: boolean; left?: boolean; run: () => void }[] };

/** 知らせと質問の窓。go は黄色いボタンで、Enterで押せる。left は左端に離して置く */
export function Dialog({ say, close, width = 600 }: { say: Say; close: () => void; width?: number }) {
  const box = useRef<HTMLDialogElement>(null);
  const go = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const d = box.current!;
    if (!d.open) d.showModal();
    go.current?.focus({ preventScroll: true });
  }, []);
  return (
    <dialog
      ref={box}
      aria-label={say.title}
      className="m-auto max-h-[calc(100vh-48px)] overflow-y-auto rounded-[10px] border border-line bg-panel p-6 leading-[1.5] text-text shadow-[0_16px_48px_rgb(0_0_0/0.6)] backdrop:bg-black/60"
      style={{ width }}
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
      onKeyDown={(e) => e.stopPropagation()}
    >
      <h2 className="mb-2 text-[15px] font-semibold">{say.title}</h2>
      {say.body}
      <div className="mt-6 flex justify-end gap-2">
        {say.buttons.map((b) => (
          <button key={b.label} ref={b.go ? go : undefined} type="button" className={`btn big ${b.go ? "go" : ""} ${b.left ? "mr-auto" : ""}`} onClick={b.run}>
            {b.label}
          </button>
        ))}
      </div>
    </dialog>
  );
}
