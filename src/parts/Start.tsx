import { Fragment } from "react";
import type { Recent } from "../api";
import { Icon, type IconName } from "../icons";
import { lang, t } from "../words";

/** pick があれば、そこから次の pick までを、まとめて押せる */
type Row = { icon: IconName; deep: number; name: string; note?: string; kind?: "drop" | "head"; color?: string; pick?: () => void; hint?: string };

/** 何も入っていないときの画面。どのフォルダを入れるかを、中身の見本で示す */
export function Start({ over, held, recents, pick, open, clear }: { over: boolean; held: number; recents: Recent[]; pick: (folder: boolean, left: boolean) => void; open: (r: Recent) => void; clear: () => void }) {
  const w = t.start;
  const left: Row[] = [
    { icon: "folder", deep: 0, name: w.show, note: w.this, kind: "drop", color: "text-yellow", pick: () => pick(true, true), hint: w.press },
    { icon: "doc", deep: 1, name: `${w.show}.drp`, note: w.drp },
    { icon: "video", deep: 1, name: `${w.show} 01.mp4`, note: w.pgm },
    { icon: "folder", deep: 1, name: "Video ISO Files", note: w.iso },
    { icon: "video", deep: 0, name: "PGM_REC_001.mov", note: w.only, kind: "drop", color: "text-yellow", pick: () => pick(false, true), hint: w.pressPgm },
  ];
  const right: Row[] = [
    { icon: "folder", deep: 0, name: t.camera(1), kind: "head" },
    { icon: "video", deep: 1, name: "A001_0821.MOV", color: "text-original" },
    { icon: "folder", deep: 0, name: t.camera(2), kind: "head" },
    { icon: "video", deep: 1, name: "C0001.MP4", color: "text-original" },
    { icon: "video", deep: 1, name: "C0002.MP4", color: "text-original" },
  ];
  return (
    <>
      <div className="grid min-h-0 flex-1 grid-cols-2 gap-1.5">
        <Drop tab={w.left} act head={w.leftHead} hint={w.leftHint} rows={left} foot={w.models} pick={() => pick(true, true)} />
        <Drop tab={w.right} act={over || held > 0} head={held ? w.heldHead(held) : w.rightHead} hint={held ? w.heldHint : w.rightHint} rows={right} pick={() => pick(true, false)} />
      </div>
      <section className="frame h-[min(300px,30vh)] flex-none" aria-label={recents.length ? w.recents : undefined} aria-hidden={recents.length ? undefined : true}>
        <div className="tabs">
          <div className="tab">{recents.length ? w.recents : t.timeline.title}</div>
          {recents.length > 0 && (
            <button type="button" className="tap mr-1 h-6 self-center px-2 text-[12px] text-sub" onClick={clear}>
              {w.clear}
            </button>
          )}
        </div>
        {recents.length ? <Recents all={recents} open={open} /> : <Ghost />}
      </section>
    </>
  );
}

/** 最近使った物。押すと、続きから開く */
function Recents({ all, open }: { all: Recent[]; open: (r: Recent) => void }) {
  const day = new Intl.DateTimeFormat(lang, { dateStyle: "medium", timeStyle: "short" });
  return (
    <div className="scroll min-h-0 flex-1 py-1">
      {all.map((r) => (
        <button key={r.root + r.place} type="button" className="grid h-8 w-full grid-cols-[16px_minmax(0,1fr)_110px_190px_minmax(0,1.4fr)] items-center gap-x-3 px-3 text-left whitespace-nowrap hover:bg-hover disabled:text-sub disabled:opacity-60 disabled:hover:bg-transparent" disabled={!r.here} title={r.here ? r.place : `${t.start.gone}\n${r.place}`} onClick={() => open(r)}>
          <span className="text-sub">
            <Icon n={r.place.endsWith(".matchback") ? "doc" : "folder"} />
          </span>
          <span className="truncate font-medium">{r.name}</span>
          <span className="text-sub">{t.start.clips(r.clips)}</span>
          <span className="text-sub">{r.here ? day.format(r.at * 1000) : t.start.gone}</span>
          <span className="truncate font-mono text-[12px] text-sub">{r.place}</span>
        </button>
      ))}
    </div>
  );
}

/** これから並ぶ物の影。カットの長さの並び（フレーム）と、そこに出るカメラ */
const CUTS: [number, number][] = [[312, 1], [286, 3], [307, 2], [450, 1], [435, 4], [414, 3], [229, 2], [438, 4], [436, 1], [252, 2], [257, 3], [304, 1], [257, 4], [325, 2], [358, 1], [340, 3], [360, 0], [255, 2], [405, 4], [468, 1], [232, 2], [335, 3], [322, 2], [353, 4], [381, 1], [279, 3], [210, 2]];
const TOTAL = CUTS.reduce((a, c) => a + c[0], 0);

function Ghost() {
  let at = 0;
  const cuts = CUTS.map(([n, cam]) => {
    const c = { left: `${(at / TOTAL) * 100}%`, width: `calc(${(n / TOTAL) * 100}% - 1px)`, cam };
    at += n;
    return c;
  });
  return (
    <div className="grid min-h-0 flex-1 grid-cols-[184px_minmax(0,1fr)] grid-rows-[28px_62fr_44fr_44fr_44fr_44fr]">
      {[-1, 0, 1, 2, 3, 4].map((row) => (
        <Fragment key={row}>
          <div className={`border-r border-b border-line ${row < 0 ? "bg-bar" : ""}`} />
          <div className={`relative border-b border-line ${row < 0 ? "bg-bar" : ""}`}>
            {row < 0 && Array.from({ length: 15 }, (_, i) => <i key={i} className="absolute top-0 h-full w-px bg-line" style={{ left: `${(i / 15) * 100}%` }} />)}
            {row >= 0 && cuts.filter((c) => row === 0 || c.cam === row).map((c) => <i key={c.left} className={`absolute top-1 bottom-1 ${row ? "rounded-[3px] bg-[#1e1e21]" : "bg-[#1a1a1d]"}`} style={{ left: c.left, width: c.width }} />)}
          </div>
        </Fragment>
      ))}
    </div>
  );
}

/** 落とす所。押しても選べる。行ごとに選ぶ物が違うときは、その行が受け持つ */
function Drop({ tab, act, head, hint, rows, foot, pick }: { tab: string; act: boolean; head: string; hint: string; rows: Row[]; foot?: string; pick: () => void }) {
  const line = (r: Row) => (
    <span key={r.name} className={`flex h-7 w-full items-center gap-2 pr-3 ${r.kind === "drop" ? "chosen" : ""} ${r.kind ? "font-medium" : "text-sub"}`} style={{ paddingLeft: 12 + 24 * r.deep }}>
      <span className={`inline-flex ${r.color ?? "text-sub"}`}>
        <Icon n={r.icon} />
      </span>
      {r.name}
      <span className="ml-auto text-[12px] font-normal text-sub">{r.note}</span>
    </span>
  );
  const groups: Row[][] = [];
  for (const r of rows) {
    if (r.pick || groups.length === 0) groups.push([r]);
    else groups[groups.length - 1].push(r);
  }
  return (
    <section className={`frame ${act ? "act" : ""}`} aria-label={tab}>
      <div className="tabs">
        <div className="tab">{tab}</div>
      </div>
      <div className="flex min-h-0 flex-1 flex-col items-center justify-center hover:bg-hover" title={t.start.press} onClick={pick}>
        <span className="block w-[400px]">
          <button type="button" className="block w-full text-left">
            <span className="block text-[20px] leading-7 font-semibold">{head}</span>
            <span className="mt-1 mb-5 block leading-5 text-sub">{hint}</span>
          </button>
          <span className="block overflow-hidden rounded-[7px] bg-bar py-1">
            {groups.map((g) =>
              g[0].pick ? (
                <button
                  key={g[0].name}
                  type="button"
                  className="block w-full text-left hover:bg-hover"
                  title={g[0].hint}
                  onClick={(e) => {
                    e.stopPropagation();
                    g[0].pick?.();
                  }}
                >
                  {g.map(line)}
                </button>
              ) : (
                g.map(line)
              ),
            )}
          </span>
          {/* 左右の見出しの高さがそろうように、右にも同じ行を置く */}
          <span className="hint mt-3 block h-[18px] whitespace-pre">{foot}</span>
        </span>
      </div>
    </section>
  );
}
