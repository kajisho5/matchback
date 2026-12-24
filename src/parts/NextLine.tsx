import type { View } from "../api";
import { api } from "../api";
import type { Act, Next } from "../next";

/** 画面のいちばん上の1行。いまやることを1つだけ言う */
export function NextLine({ next, view, act }: { next: Next; view: View; act: (a: Act, file?: number) => void }) {
  const u = view.update;
  return (
    <section className="flex h-11 flex-none items-center gap-2 rounded-[7px] border border-line bg-panel pr-2 pl-3 whitespace-nowrap" aria-live="polite">
      <span className="mr-1 text-sub">{next.mark}</span>
      <span className="mr-2 min-w-0 truncate" title={next.text}>
        {next.text}
      </span>
      {next.part !== undefined && next.mark === "作業中" && <Meter part={next.part} />}
      {next.buttons.map((b) => (
        <button key={b.act} type="button" className={`btn big ${b.go ? "go" : ""}`} disabled={!!b.why} title={b.why} onClick={() => act(b.act, next.file)}>
          {b.label}
        </button>
      ))}
      <span className="ml-auto flex items-center gap-2 pl-4">
        {u.part !== null ? (
          <span className="flex items-center gap-2 text-sub">
            新しいバージョンを入れています
            <Meter part={u.part} short />
          </span>
        ) : (
          u.version && (
            <button type="button" className="btn big" onClick={api.installUpdate} disabled={view.sending !== null} title={view.sending ? "DaVinciに送り終わると押せます" : "入れ替えて開き直します。入れた素材と合わせた結果は、そのまま残ります。"}>
              バージョン{u.version}に入れ替える
            </button>
          )
        )}
        {next.far.map((b) => (
          <button key={b.label} type="button" className="btn big" disabled={!!b.why} title={b.why} onClick={() => act(b.act, next.file)}>
            {b.label}
          </button>
        ))}
      </span>
    </section>
  );
}

function Meter({ part, short }: { part: number | null; short?: boolean }) {
  return (
    <span className={`mr-1 block h-1 flex-none overflow-hidden rounded-full bg-ctl-hi ${short ? "w-20" : "w-40"}`} role="progressbar" aria-valuenow={part === null ? undefined : Math.round(part * 100)}>
      {part === null ? <i className="meter-idle block h-1 w-1/3 bg-text" /> : <i className="block h-1 bg-text" style={{ width: `${Math.max(2, part * 100)}%` }} />}
    </span>
  );
}
