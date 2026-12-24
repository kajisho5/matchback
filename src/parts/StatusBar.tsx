import type { File, Lanes, View } from "../api";
import { fpsOf, length } from "../clock";
import { Icon } from "../icons";
import { settled, usable } from "../next";

const COLOR = { original: "bg-original", live: "bg-live", undecided: "bg-warn" };

/** いちばん下の1行。どれだけ元素材に替わったか */
export function StatusBar({ view, lanes }: { view: View; lanes: Lanes }) {
  const show = view.show;
  if (!show)
    return (
      <Line>
        <span className="text-sub">素材は読むだけです。書き換えたり、外へ送ったりしません。</span>
      </Line>
    );
  const used = view.files.filter(usable);
  const bad = view.files.filter((f) => f.used && (f.state === "failed" || f.state === "gone")).length;
  const open = used.filter((f) => f.state === "undecided").length;
  const all = used.length > 0 && used.every(settled);
  const sum = (k: string) => lanes.air.filter((b) => b.fill === k).reduce((a, b) => a + b.b - b.a, 0) / fpsOf(show);
  const none = view.files.length > 0 ? show.cameras.filter((c) => !used.some((f) => f.camera === c.n)).map((c) => c.n) : [];
  return (
    <Line path={show.root}>
      {all && (
        <span className="flex items-center gap-1.5 text-ok">
          <Icon n="ok" s={14} />
          {fitted(used)}
        </span>
      )}
      {open > 0 && !view.job && <Warn text={`${open}本決められません`} />}
      {bad > 0 && <Warn text={`${bad}本は使えません`} />}
      {!all && open === 0 && bad === 0 && <span>{view.files.length ? "合ったカメラから、収録の映像が元素材に替わります。" : "素材は読むだけです。書き換えたり、外へ送ったりしません。"}</span>}
      {(["original", "live", "undecided"] as const).map((k) => {
        const s = sum(k);
        if (s === 0 && k !== "original") return null;
        return (
          <span key={k} className="flex items-center gap-1.5">
            <i className={`h-[3px] w-2.5 ${COLOR[k]}`} />
            {{ original: "元素材", live: "収録のまま", undecided: "未定" }[k]} {length(s)}
          </span>
        );
      })}
      {all && none.length > 0 && <span className="text-sub">{none.map((n) => `${n}カメ`).join("、")}は元素材が入っていません</span>}
    </Line>
  );
}

/** 手で決めた物は「合った」に数えない */
export function fitted(used: File[]): string {
  const hand = used.filter((f) => f.state === "hand").length;
  const auto = used.length - hand;
  if (hand === 0) return auto === 1 ? "1本が合いました" : `${auto}本とも合いました`;
  return `${auto ? `${auto}本が合い、` : ""}${hand}本は手で決めました`;
}

function Warn({ text }: { text: string }) {
  return (
    <span className="flex items-center gap-1.5 text-warn">
      <Icon n="warn" s={14} />
      {text}
    </span>
  );
}

function Line({ children, path }: { children: React.ReactNode; path?: string }) {
  return (
    <footer className="flex h-[30px] flex-none items-center gap-4 px-1.5 text-[12px] whitespace-nowrap">
      {children}
      {path && (
        <span className="ml-auto min-w-0 truncate font-mono text-sub" title={path}>
          {path}
        </span>
      )}
    </footer>
  );
}
