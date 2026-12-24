import type { File, Fill, Lanes, Sel, View } from "../api";
import { api } from "../api";
import { fpsOf } from "../clock";
import { Icon } from "../icons";
import { settled, usable } from "../next";
import { t } from "../words";

const COLOR = { original: "bg-original", live: "bg-live", undecided: "bg-warn" };

type Props = {
  view: View;
  lanes: Lanes;
  k: number;
  sel: Sel;
  choose: (s: Sel) => void;
  openFile: (id: number) => void;
  go: (k: number) => void;
  /** 「保存しました」などの、短い知らせ */
  told: string | null;
};

/** 何も入っていないとき */
export const QuietBar = () => (
  <Line>
    <span className="px-1.5 text-sub">{t.status.safe}</span>
  </Line>
);

/** いちばん下の1行。どれだけ元素材に替わったか。どれも、押すとその所へ移る */
export function StatusBar({ view, lanes, k, sel, choose, openFile, go, told }: Props) {
  const w = t.status;
  const show = view.show!;
  const used = view.files.filter(usable);
  const bad = view.files.filter((f) => f.used && (f.state === "failed" || f.state === "gone")).length;
  const open = used.filter((f) => f.state === "undecided").length;
  const all = used.length > 0 && used.every(settled) && bad === 0;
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
      {told && (
        <span className="flex items-center gap-1.5 px-1.5 text-ok" role="status">
          <Icon n="ok" s={14} />
          {told}
        </span>
      )}
      {all && !told && (
        <Item className="text-ok" title={w.result} press={() => choose({ kind: "air" })}>
          <Icon n="ok" s={14} />
          {w.synced(used.filter((f) => f.state === "matched").length, used.filter((f) => f.state === "hand").length)}
        </Item>
      )}
      {open > 0 && !view.job && (
        <Item className="text-warn" title={w.reviewHint} press={() => each((f) => f.used && f.state === "undecided")}>
          <Icon n="warn" s={14} />
          {w.review(open)}
        </Item>
      )}
      {bad > 0 && (
        <Item className="text-warn" title={w.unusableHint} press={() => each((f) => f.used && (f.state === "failed" || f.state === "gone"))}>
          <Icon n="warn" s={14} />
          {w.unusable(bad)}
        </Item>
      )}
      {!all && open === 0 && bad === 0 && <span className="px-1.5">{view.files.length ? w.progress : w.safe}</span>}
      {(["original", "live", "undecided"] as const).map((kind) => {
        const s = sum(kind);
        if (s === 0) return null;
        return (
          <Item key={kind} title={w.fillHint(w.fill[kind])} press={() => seek(kind)}>
            <i className={`h-[3px] w-2.5 ${COLOR[kind]}`} />
            {w.fill[kind]} {t.duration(s)}
          </Item>
        );
      })}
      {all && none.length > 0 && (
        <Item className="text-sub" title={w.noneHint} press={() => choose({ kind: "camera", n: none[(none.indexOf(sel.kind === "camera" ? sel.n : -1) + 1) % none.length] })}>
          {w.none(t.join(none.map(t.camera)))}
        </Item>
      )}
    </Line>
  );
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
        <button type="button" className="tap ml-auto h-6 min-w-0 truncate px-1.5 font-mono text-sub" title={`${path}\n${t.status.folder}`} onClick={() => api.reveal(path)}>
          {path}
        </button>
      )}
    </footer>
  );
}
