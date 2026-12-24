import type { File, Fill, Lanes, Sel, View } from "../api";
import { api } from "../api";
import { fpsOf, length } from "../clock";
import { Icon } from "../icons";
import { settled, usable } from "../next";

const NAME = { original: "元素材", live: "収録のまま", undecided: "未定" };
const COLOR = { original: "bg-original", live: "bg-live", undecided: "bg-warn" };

type Props = {
  view: View;
  lanes: Lanes;
  k: number;
  sel: Sel;
  choose: (s: Sel) => void;
  openFile: (id: number) => void;
  go: (k: number) => void;
};

const SAFE = "素材は読むだけです。書き換えたり、外へ送ったりしません。";

/** 何も入っていないとき */
export const QuietBar = () => (
  <Line>
    <span className="px-1.5 text-sub">{SAFE}</span>
  </Line>
);

/** いちばん下の1行。どれだけ元素材に替わったか。どれも、押すとその所へ移る */
export function StatusBar({ view, lanes, k, sel, choose, openFile, go }: Props) {
  const show = view.show!;
  const used = view.files.filter(usable);
  const bad = view.files.filter((f) => f.used && (f.state === "failed" || f.state === "gone")).length;
  const open = used.filter((f) => f.state === "undecided").length;
  const all = used.length > 0 && used.every(settled);
  const sum = (k: string) => lanes.air.filter((b) => b.fill === k).reduce((a, b) => a + b.b - b.a, 0) / fpsOf(show);
  /** その色の所を、いまの場所から順にたどる */
  const seek = (fill: Fill) => {
    const all = lanes.air.filter((b) => b.fill === fill);
    const to = all.find((b) => b.a > k) ?? all[0];
    choose({ kind: "air" });
    if (to) go(to.a);
  };
  /** 当てはまる素材を、押すたびに順に選ぶ */
  const each = (is: (f: File) => boolean) => {
    const all = view.files.filter(is);
    const i = all.findIndex((f) => sel.kind === "file" && f.id === sel.id);
    openFile(all[(i + 1) % all.length].id);
  };
  const none = view.files.length > 0 ? show.cameras.filter((c) => !used.some((f) => f.camera === c.n)).map((c) => c.n) : [];
  return (
    <Line path={show.root}>
      {all && (
        <Item className="text-ok" title="できあがりを見る" press={() => choose({ kind: "air" })}>
          <Icon n="ok" s={14} />
          {fitted(used)}
        </Item>
      )}
      {open > 0 && !view.job && (
        <Item className="text-warn" title="その素材を選ぶ" press={() => each((f) => f.used && f.state === "undecided")}>
          <Icon n="warn" s={14} />
          {open}本決められません
        </Item>
      )}
      {bad > 0 && (
        <Item className="text-warn" title="その素材を選んで、理由を見る" press={() => each((f) => f.used && (f.state === "failed" || f.state === "gone"))}>
          <Icon n="warn" s={14} />
          {bad}本は使えません
        </Item>
      )}
      {!all && open === 0 && bad === 0 && <span className="px-1.5">{view.files.length ? "合ったカメラから、収録の映像が元素材に替わります。" : SAFE}</span>}
      {(["original", "live", "undecided"] as const).map((kind) => {
        const s = sum(kind);
        if (s === 0) return null;
        return (
          <Item key={kind} title={`${NAME[kind]}の所へ移る。続けて押すと、次の所へ`} press={() => seek(kind)}>
            <i className={`h-[3px] w-2.5 ${COLOR[kind]}`} />
            {NAME[kind]} {length(s)}
          </Item>
        );
      })}
      {all && none.length > 0 && (
        <Item className="text-sub" title="そのカメラを選ぶ" press={() => choose({ kind: "camera", n: none[(none.indexOf(sel.kind === "camera" ? sel.n : -1) + 1) % none.length] })}>
          {none.map((n) => `${n}カメ`).join("、")}は元素材が入っていません
        </Item>
      )}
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

function Item({ className = "", title, press, children }: { className?: string; title: string; press: () => void; children: React.ReactNode }) {
  return (
    <button type="button" className={`tap flex h-6 items-center gap-1.5 px-1.5 ${className}`} title={title} onClick={press}>
      {children}
    </button>
  );
}

function Line({ children, path }: { children: React.ReactNode; path?: string }) {
  return (
    <footer className="flex h-[30px] flex-none items-center gap-1 text-[12px] whitespace-nowrap">
      {children}
      {path && (
        <button type="button" className="tap ml-auto h-6 min-w-0 truncate px-1.5 font-mono text-sub" title={`${path}\n押すと、このフォルダを開きます`} onClick={() => api.reveal(path)}>
          {path}
        </button>
      )}
    </footer>
  );
}
