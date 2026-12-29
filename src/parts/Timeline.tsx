import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Fill, Lanes, Sel, Show, View } from "../api";
import { thumbUrl } from "../api";
import { Clock, fpsOf, typed } from "../clock";
import { IconButton } from "../icons";
import { clipMenu, type Commands } from "../menu";
import { t } from "../words";
import { useRightClick } from "./Shell";
import { Typed } from "./Typed";

const HEAD = 184;
const RULER = 28;
const AIR = 62;
const COLOR: Record<Fill, [string, string]> = { original: ["#1f4f3b", "#4cc38a"], live: ["#36363b", "#8d8d96"], undecided: ["#6b4a2a", "#ffab5e"] };
/** 目盛りと小さい絵を並べる間隔の候補（秒） */
const STEPS = [0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 30, 60, 120, 300, 600, 1200, 1800, 3600];

/** メニューからタイムラインを広げる・縮めるための受け口。0は全体 */
export type Zoom = { by: (d: -1 | 0 | 1) => void };

/** 小さい絵の控え。同じ本番の間だけ使い回す */
class Thumbs {
  private readonly got = new Map<string, HTMLImageElement | null>();
  /** カメラごとの、出せる絵の一覧（フレームの順） */
  private readonly have = new Map<string, [number, HTMLImageElement][]>();
  constructor(private readonly ring: () => void) {}

  /** その場所の絵。まだ届いていなければ、届くまでの間は、近くの絵で代わりをする */
  get(cam: number, frame: number, h: number, gray: boolean): HTMLImageElement | null {
    const url = thumbUrl(cam, frame, h, gray);
    const lane = `${cam} ${gray}`;
    const img = this.got.get(url);
    if (img === undefined) {
      const p = new Image();
      this.got.set(url, null);
      p.onload = () => {
        this.got.set(url, p);
        const l = this.have.get(lane) ?? [];
        l.splice(after(l, frame), 0, [frame, p]);
        this.have.set(lane, l);
        this.ring();
      };
      p.src = url;
    }
    if (img) return img;
    const l = this.have.get(lane) ?? [];
    const i = after(l, frame);
    const [a, b] = [l[i - 1], l[i]];
    return (!b || (a && frame - a[0] <= b[0] - frame) ? a : b)?.[1] ?? null;
  }
}

/** 並んだ絵の中で、そのフレームより後ろの最初の場所 */
function after(l: [number, unknown][], frame: number): number {
  let [a, b] = [0, l.length];
  while (a < b) {
    const m = (a + b) >> 1;
    if (l[m][0] <= frame) a = m + 1;
    else b = m;
  }
  return a;
}

type Props = { view: View; lanes: Lanes; wave: Uint8Array; sel: Sel; choose: (s: Sel) => void; k: number; seek: (k: number) => void; playing: boolean; act: boolean; inside: { time: string; press: () => void } | null; zoomer: React.RefObject<Zoom | null>; canZoom: (out: boolean, into: boolean) => void; commands: React.RefObject<Commands> };

export function Timeline({ view, lanes, wave, sel, choose, k, seek, playing, act, inside, zoomer, canZoom, commands }: Props) {
  const right = useRightClick();
  const show = view.show!;
  const fps = fpsOf(show);
  const clock = useMemo(() => new Clock(show, show.drop), [show.num, show.den, show.drop]);
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [room, setRoom] = useState<[number, number]>([0, 0]);
  const [zoom, setZoom] = useState(1);
  const [left, setLeft] = useState(0);
  const [beat, setBeat] = useState(0);
  const pend = useRef(0);
  // 絵が次々に届いても、描き直しは1回にまとめる
  const thumbs = useMemo(
    () =>
      new Thumbs(() => {
        pend.current ||= requestAnimationFrame(() => {
          pend.current = 0;
          setBeat((b) => b + 1);
        });
      }),
    [show.generation, show.pictures],
  );

  useLayoutEffect(() => {
    const el = box.current!;
    const fit = () => setRoom([Math.max(100, el.clientWidth - HEAD), el.clientHeight]);
    fit();
    const o = new ResizeObserver(fit);
    o.observe(el);
    return () => o.disconnect();
  }, []);

  const [w, h] = room;
  const cams = show.cameras.map((c) => c.n);
  const rowH = Math.max(28, Math.min(44, Math.floor((h - RULER - AIR) / Math.max(1, cams.length))));
  const tall = RULER + AIR + rowH * cams.length;
  const max = Math.max(1, (show.total * 20) / Math.max(1, w)); // 1フレームが20ドットになるまで広げられる
  const px = (w * zoom) / show.total; // 1フレームの幅
  const wide = show.total * px;
  const x0 = Math.max(0, Math.min(left, wide - w));
  const X = useCallback((f: number) => f * px - x0, [px, x0]);

  const zoomTo = (z: number, at: number) => {
    const to = Math.max(1, Math.min(max, z));
    const f = (at + x0) / px;
    setZoom(to);
    setLeft(Math.max(0, f * ((w * to) / show.total) - at));
  };

  // 再生位置を真ん中にして、広げる・縮める。0は全体
  const by = (d: -1 | 0 | 1) => (d === 0 ? (setZoom(1), setLeft(0)) : zoomTo(zoom * 1.6 ** d, Math.max(0, Math.min(w, X(k)))));
  zoomer.current = { by };
  useEffect(() => canZoom(zoom > 1, zoom < max), [zoom > 1, zoom < max]); // eslint-disable-line

  // 再生中や、キーで動かして外へ出たら、追いかける
  useEffect(() => {
    const x = k * px;
    if (x < x0 || x > x0 + w - 2) setLeft(Math.max(0, x - w * (playing ? 0.05 : 0.5)));
  }, [k, px, w]); // eslint-disable-line

  // いちばん大きい音に合わせて、波の高さを決める
  const loud = useMemo(() => wave.reduce((a, b) => Math.max(a, b), 0), [wave]);

  const list = view.files;
  const row = sel.kind === "camera" ? sel.n : sel.kind === "file" ? (list.find((f) => f.id === sel.id)?.camera ?? -1) : 0;

  useLayoutEffect(() => {
    const c = canvas.current;
    if (!c || w <= 0) return;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    const [cw, ch] = [Math.round(w * dpr), Math.round(tall * dpr)];
    if (c.width !== cw || c.height !== ch) [c.width, c.height] = [cw, ch];
    const g = c.getContext("2d")!;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, w, tall);
    g.imageSmoothingQuality = "high";

    // 目盛り
    g.fillStyle = "#0f0f10";
    g.fillRect(0, 0, w, RULER);
    const step = STEPS.find((s) => s * fps * px >= 78) ?? 7200;
    g.font = "11px -apple-system, 'Segoe UI', sans-serif";
    g.textBaseline = "top";
    const sec0 = Math.floor(((show.origin % clock.day) + x0 / px) / fps / step) * step;
    for (let s = sec0; ; s += step) {
      const f = step >= 1 ? wholeSecond(clock, s) - (show.origin % clock.day) : Math.round(s * fps) - (show.origin % clock.day);
      const x = X(f);
      if (x > w) break;
      if (x < -90) continue;
      g.fillStyle = "#242428";
      g.fillRect(Math.round(x), 0, 1, RULER);
      g.fillStyle = "#a6a6ad";
      const t = clock.tc(show.origin + f);
      g.fillText(step >= 1 ? t.slice(0, 8) : t, Math.round(x) + 5, 5);
    }
    g.fillStyle = "#242428";
    g.fillRect(0, RULER - 1, w, 1);

    /** 段1つぶんの小さい絵を、left〜right の間に並べる */
    const film = (cam: number, a: number, b: number, y: number, hh: number, gray: boolean) => {
      const tw = (hh * show.width) / show.height;
      const st = STEPS.find((s) => s * fps * px >= tw) ?? 7200;
      const unit = st * fps;
      const need = hh * dpr > 44 ? 72 : 44;
      for (let i = Math.floor(Math.max(a, x0 / px) / unit); i * unit < Math.min(b, (x0 + w) / px); i++) {
        const img = thumbs.get(cam, Math.min(show.total - 1, Math.max(0, Math.round(i * unit))), need, gray);
        if (!img) continue;
        const [s, e] = [X(i * unit), X((i + 1) * unit)];
        for (let x = s; x < e - 0.5; x += tw) {
          const cut = Math.min(tw, e - x);
          g.drawImage(img, 0, 0, (img.naturalWidth * cut) / tw, img.naturalHeight, x, y, cut, hh);
        }
      }
    };
    const clip = (x: number, y: number, ww: number, hh: number, r: number, f: () => void) => {
      g.save();
      g.beginPath();
      if (r) g.roundRect(x, y, ww, hh, r);
      else g.rect(x, y, ww, hh);
      g.clip();
      f();
      g.restore();
    };

    // PGM。上の線が、元素材に替わった所（緑）と、収録のままの所（灰）を示す
    const yy = RULER;
    clip(0, yy + 7, w, 36, 0, () => {
      g.fillStyle = "#000";
      g.fillRect(X(0), yy + 7, wide, 36);
      film(0, 0, show.total, yy + 7, 36, false);
    });
    for (const b of lanes.air) {
      const [a, e] = [X(b.a), X(b.b)];
      if (e < 0 || a > w) continue;
      g.fillStyle = COLOR[b.fill][1];
      g.fillRect(a, yy + 3, Math.max(0.6, e - a - (px > 0.2 ? 0.5 : 0)), 3);
    }
    if (loud > 0) {
      g.fillStyle = "#4fb6d8";
      const [mid, half] = [yy + 52, 8.5];
      for (let x = Math.max(0, Math.floor(X(0))); x < w; x++) {
        const [a, e] = [((x + x0) / px / fps) * 50, ((x + 1 + x0) / px / fps) * 50];
        let p = 0;
        for (let i = Math.floor(a); i < Math.max(e, Math.floor(a) + 1) && i < wave.length; i++) p = Math.max(p, wave[i]);
        if (a >= wave.length) break;
        // 小さい音も見えるように、少し持ち上げる
        const v = Math.max(0.5, Math.min(1, p / loud) ** 0.7 * half);
        g.fillRect(x, mid - v, 1, v * 2);
      }
    }
    // カットの切れ目
    if (px * 40 > 1) {
      g.fillStyle = "#080809";
      for (const c of show.cuts) if (c > 0) g.fillRect(Math.round(X(c)), yy + 7, 1, 36);
    }

    // カメラごとの段。PGMに出ている区間だけ明るくする
    cams.forEach((cam, n) => {
      const y = RULER + AIR + n * rowH;
      const hh = rowH - 9;
      const mine = shown(show, cam);
      for (const b of lanes.cameras[cam] ?? []) {
        const [a, e] = [X(b.a), X(b.b)];
        if (e < 0 || a > w) continue;
        const ww = Math.max(1, e - a - 1);
        const [dim, lit] = COLOR[b.fill];
        const gray = b.fill === "live";
        clip(a, y + 3, ww, hh + 3, Math.min(3, ww / 2), () => {
          g.fillStyle = dim;
          g.fillRect(a, y + 3, ww, 3);
          g.fillStyle = "#000";
          g.fillRect(a, y + 6, ww, hh);
          g.globalAlpha = 0.3;
          film(cam, b.a, b.b, y + 6, hh, gray);
          g.globalAlpha = 1;
          for (const [s, t] of mine) {
            const [l, r] = [Math.max(b.a, s), Math.min(b.b, t)];
            if (r <= l || X(r) < 0 || X(l) > w) continue;
            const lw = Math.max(1.5, X(r) - X(l) - 0.5);
            g.fillStyle = lit;
            g.fillRect(X(l), y + 3, lw, 3);
            clip(X(l), y + 6, lw, hh, 0, () => film(cam, l, r, y + 6, hh, gray));
          }
        });
      }
      g.fillStyle = "#242428";
      g.fillRect(0, y - 1, w, 1);
    });
  }, [lanes, wave, loud, w, tall, rowH, px, x0, beat, show, clock, fps, X, thumbs, wide, cams.join()]); // eslint-disable-line

  const at = (e: React.PointerEvent | React.MouseEvent) => {
    const r = canvas.current!.getBoundingClientRect();
    return { f: Math.max(0, Math.min(show.total - 1, Math.floor((e.clientX - r.left + x0) / px))), y: e.clientY - r.top };
  };
  /** その場所にある物 */
  const under = (f: number, y: number): Sel | null => {
    if (y < RULER) return null;
    if (y < RULER + AIR) return { kind: "air" };
    const cam = cams[Math.floor((y - RULER - AIR) / rowH)];
    if (cam === undefined) return null;
    const b = lanes.cameras[cam]?.find((x) => x.a <= f && f < x.b);
    return b?.file != null ? { kind: "file", id: b.file } : { kind: "camera", n: cam };
  };
  const drag = useRef(false);
  const down = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    const { f, y } = at(e);
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = true;
    seek(f);
    const it = under(f, y);
    if (it) choose(it);
  };

  // 指で広げる・縮める、横に送る
  useEffect(() => {
    const el = canvas.current!;
    const wheel = (e: WheelEvent) => {
      const r = el.getBoundingClientRect();
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        zoomTo(zoom * Math.exp(-e.deltaY * 0.01), e.clientX - r.left);
      } else if (zoom > 1 && (Math.abs(e.deltaX) > Math.abs(e.deltaY) || e.shiftKey)) {
        e.preventDefault();
        setLeft(Math.max(0, Math.min(wide - w, x0 + (e.deltaX || e.deltaY))));
      }
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  });

  const x = X(k);
  const name = (cam: number) => {
    const mine = list.filter((f) => f.camera === cam && f.used && (f.state === "matched" || f.state === "hand" || f.state === "undecided")).sort((a, b) => (a.span?.[0] ?? 0) - (b.span?.[0] ?? 0));
    if (mine.length === 0) return view.job || !view.ready ? t.timeline.still : t.timeline.none;
    return mine[0].name + (mine.length > 1 ? t.timeline.more(mine.length - 1) : "") + (mine.every((f) => f.info && !f.info.sound) ? t.timeline.silent : "");
  };
  const mark = (on: boolean) => (on ? "chosen" : "hover:bg-hover");

  return (
    <section className={`frame ${act ? "act" : ""}`} data-panel="timeline" aria-label={t.timeline.title}>
      <div className="tabs">
        <div className="tab">
          <span className="truncate">{show.name}</span>
        </div>
        <div className="flex items-center gap-1 pr-2 text-sub">
          <IconButton n="out" s={16} label={t.timeline.out} why={t.timeline.outWhy} disabled={zoom <= 1} onClick={() => by(-1)} />
          <IconButton n="zin" s={16} label={t.timeline.in} why={t.timeline.inWhy} disabled={zoom >= max} onClick={() => by(1)} />
        </div>
      </div>
      <div ref={box} className="scroll relative min-h-0 flex-1 overflow-x-hidden">
        <div className="relative" style={{ height: tall }}>
          <div className="absolute top-0 left-0 border-r border-line" style={{ width: HEAD }}>
            <div className="flex items-center gap-1 border-b border-line bg-bar px-1 font-mono text-[11px]" style={{ height: RULER }}>
              <Typed
                show={clock.tc(show.origin + k)}
                value={clock.tc(show.origin + k)}
                width={83}
                label={t.timeline.head}
                hint={t.timeline.typeHint}
                put={(s) => {
                  const at = typed(clock, show.origin, s);
                  if (at !== null) seek(at);
                  return at !== null;
                }}
              />
              {inside && (
                <button type="button" className="tap px-1 text-sub" title={t.timeline.inside} onClick={inside.press}>
                  {inside.time}
                </button>
              )}
            </div>
            <button type="button" className={`flex w-full flex-col justify-center border-b border-line px-2 text-left ${mark(sel.kind === "air")}`} style={{ height: AIR }} onClick={() => choose({ kind: "air" })}>
              <b className="leading-4 font-semibold">PGM</b>
              <small className="text-[11px] leading-[14px] text-sub">{show.sound ? t.timeline.pgmAudio : t.timeline.noAudio}</small>
            </button>
            {cams.map((n) => (
              <button key={n} type="button" className={`flex w-full border-b border-line px-2 text-left ${rowH > 34 ? "flex-col justify-center" : "items-center gap-1.5"} ${mark(row === n)}`} style={{ height: rowH }} title={name(n)} onClick={() => choose({ kind: "camera", n })}>
                <b className="flex-none leading-4 font-semibold">{t.camera(n)}</b>
                <small className="block max-w-full min-w-0 truncate text-[11px] leading-[14px] text-sub">{name(n)}</small>
              </button>
            ))}
          </div>
          <div className="absolute top-0 overflow-hidden" style={{ left: HEAD, width: w, height: tall }}>
            <canvas
              ref={canvas}
              className="block"
              style={{ width: w, height: tall }}
              role="slider"
              aria-label={t.timeline.head}
              aria-valuemin={0}
              aria-valuemax={show.total}
              aria-valuenow={k}
              aria-valuetext={clock.tc(show.origin + k)}
              onPointerDown={down}
              onPointerMove={(e) => drag.current && seek(at(e).f)}
              onPointerUp={() => (drag.current = false)}
              onPointerCancel={() => (drag.current = false)}
              onContextMenu={(e) => {
                const { f, y } = at(e);
                const it = under(f, y);
                if (it) choose(it);
                if (it?.kind === "file") right(e, () => clipMenu(commands.current));
              }}
            />
            {x >= -6 && x <= w + 6 && (
              <>
                <i className="pointer-events-none absolute top-0 w-px bg-head" style={{ left: x, height: tall }} />
                <i className="pointer-events-none absolute top-0 h-2 w-[11px] bg-head" style={{ left: x - 5, clipPath: "polygon(0 0,100% 0,50% 100%)" }} />
              </>
            )}
          </div>
        </div>
      </div>
      {zoom > 1 && (
        <Slide wide={wide} w={w} x={x0} move={setLeft} />
      )}
    </section>
  );
}

/** 広げているときの、横の送り。棒をつかむか、棒の外を押す */
function Slide({ wide, w, x, move }: { wide: number; w: number; x: number; move: (x: number) => void }) {
  const from = useRef<number | null>(null);
  const long = Math.max(24, (w / wide) * w);
  const at = (x / Math.max(1, wide - w)) * (w - long);
  const to = (left: number) => move(Math.max(0, Math.min(1, left / Math.max(1, w - long))) * (wide - w));
  return (
    <div
      className="group/slide relative h-3 flex-none bg-bar"
      style={{ marginLeft: HEAD }}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        const p = e.clientX - e.currentTarget.getBoundingClientRect().left;
        e.currentTarget.setPointerCapture(e.pointerId);
        // 棒の外を押したら、棒の真ん中がそこへ来る
        from.current = p >= at && p <= at + long ? p - at : long / 2;
        to(p - from.current);
      }}
      onPointerMove={(e) => from.current !== null && to(e.clientX - e.currentTarget.getBoundingClientRect().left - from.current)}
      onPointerUp={() => (from.current = null)}
      onPointerCancel={() => (from.current = null)}
    >
      <i className="absolute top-1 h-1 rounded-full bg-strong group-hover/slide:bg-active" style={{ left: at, width: long }} />
    </div>
  );
}

/** タイムコードの、その秒のいちばん頭のフレーム */
function wholeSecond(clock: Clock, s: number): number {
  const two = (x: number) => String(x).padStart(2, "0");
  const sec = ((s % 86400) + 86400) % 86400;
  const [h, m, r] = [Math.floor(sec / 3600), Math.floor(sec / 60) % 60, sec % 60];
  // ドロップフレームでは、分の頭に無い番号がある
  const f = clock.drop && r === 0 && m % 10 !== 0 ? clock.base / 15 : 0;
  return (clock.frame(`${two(h)}:${two(m)}:${two(r)}:${two(f)}`) ?? 0) + (s >= 86400 ? clock.day : 0);
}

/** そのカメラがPGMに出ている区間 */
export function shown(show: Pick<Show, "cuts" | "shots" | "total">, cam: number): [number, number][] {
  return show.cuts.flatMap((a, i) => (show.shots[i] === cam ? [[a, show.cuts[i + 1] ?? show.total] as [number, number]] : []));
}
