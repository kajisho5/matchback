import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Pair, Sel, Shot, View } from "../api";
import { api, frameUrl } from "../api";
import { Clock, fpsOf } from "../clock";
import { IconButton } from "../icons";
import { Playback } from "../playback";

type Picture = ImageBitmap | null;

/** 絵を1枚取り寄せる。少し前の物は手元に残しておく */
const cache = new Map<string, Promise<Picture>>();
function load(shot: Shot | null, w: number, h: number, generation: number): Promise<Picture> {
  if (!shot) return Promise.resolve(null);
  const url = frameUrl(shot, w, h);
  const key = `${generation} ${url}`;
  let p = cache.get(key);
  if (!p) {
    p = fetch(url)
      .then((r) => (r.ok ? r.blob() : Promise.reject(new Error("絵がありません"))))
      .then((b) => createImageBitmap(b))
      .catch(() => {
        cache.delete(key);
        return null;
      });
    cache.set(key, p);
    if (cache.size > 80) cache.delete(cache.keys().next().value!);
  }
  return p;
}

type Props = {
  view: View;
  sel: Sel;
  k: number;
  /** 再生に合わせて進める、動かして再生を続ける、動かして止める */
  seek: (k: number) => void;
  jump: (k: number) => void;
  halt: (k: number) => void;
  cut: (d: -1 | 1) => void;
  cue: number;
  pair: Pair;
  setPair: (p: Pair) => void;
  playing: boolean;
  setPlaying: (on: boolean) => void;
  wipe: boolean;
  setWipe: (on: boolean) => void;
};

export function Monitor({ view, sel, k, seek, jump, halt, cut, cue, pair, setPair, playing, setPlaying, wipe, setWipe }: Props) {
  const show = view.show!;
  const clock = new Clock(show, show.drop);
  const fps = fpsOf(show);
  const file = sel.kind === "file" ? view.files.find((f) => f.id === sel.id) : undefined;
  const bad = file?.state === "undecided";

  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState<[number, number]>([0, 0]);
  const [ready, setReady] = useState(false);

  // 画面の形に合わせて、いちばん大きく出す
  useLayoutEffect(() => {
    const el = box.current!;
    const fit = () => {
      const [w, h] = [el.clientWidth - 8, el.clientHeight - 8];
      const r = show.width / show.height;
      const pw = Math.max(16, Math.floor(Math.min(w, h * r) / 2) * 2);
      setSize([pw, Math.max(16, Math.floor(pw / r / 2) * 2)]);
    };
    fit();
    const o = new ResizeObserver(fit);
    o.observe(el);
    return () => o.disconnect();
  }, [show.width, show.height]);

  const [w, h] = size;
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const [pw, ph] = [Math.round((w * dpr) / 2) * 2, Math.round((h * dpr) / 2) * 2];

  const paint = useCallback(
    (l: Picture, r: Picture) => {
      const c = canvas.current;
      if (!c) return;
      if (c.width !== pw || c.height !== ph) [c.width, c.height] = [pw, ph];
      const g = c.getContext("2d")!;
      g.fillStyle = "#000";
      g.fillRect(0, 0, pw, ph);
      const half = Math.floor(pw / 2);
      const side = (p: Picture, x: number, width: number) => {
        if (p) g.drawImage(p, (x / pw) * p.width, 0, (width / pw) * p.width, p.height, x, 0, width, ph);
      };
      if (wipe) {
        side(l, 0, half);
        side(r, half, pw - half);
      } else side(r ?? null, 0, pw);
    },
    [pw, ph, wipe],
  );

  // 止まっているとき。続けて動かされたら、いちばん新しい所だけを取り寄せる
  const want = useRef(0);
  const placed = file ? `${file.camera} ${file.span?.[0]} ${file.shift}` : `${view.lanes}`;
  useEffect(() => {
    if (playing || w === 0) return;
    const me = ++want.current;
    let live = true;
    void api.pair(sel, k).then(async (p) => {
      if (!live) return;
      setPair(p);
      const got = await Promise.all([load(p.left, pw, ph, show.generation), load(p.right, pw, ph, show.generation)]);
      if (me === want.current) {
        paint(got[0], got[1]);
        setReady(true);
      }
    });
    return () => {
      live = false;
    };
  }, [k, sel, placed, playing, pw, ph, w, paint, show.generation, setPair]);

  // 再生
  const at = useRef(k);
  at.current = k;
  useEffect(() => {
    if (!playing || w === 0) return;
    let asked = 0;
    const big = Math.min(pw, 1280);
    const p = new Playback(
      sel,
      at.current >= show.total - 2 ? 0 : at.current,
      show.total,
      fps,
      [big, Math.round((big * show.height) / show.width / 2) * 2],
      (now, l, r) => {
        paint(l, r);
        seek(now);
        // 名前と時刻は、読める速さで追いかければ足りる
        if (now - asked >= 6 || now < asked) {
          asked = now;
          void api.pair(sel, now).then(setPair);
        }
      },
      () => setPlaying(false),
    );
    return () => p.stop();
    // 見ている物や場所が変わったら、そこから再生し直す
  }, [playing, cue, sel, w, pw, ph, paint, fps, show.total, show.width, show.height, seek, setPair, setPlaying]);

  const cuts = show.cuts;
  const now = cuts.findLastIndex((c) => c <= k);
  const waiting = file && (file.state === "waiting" || file.state === "working" || file.state === "reading");
  const move = file && file.span !== null && !waiting ? file : undefined;
  const step = (d: number) => move && api.nudge(move.id, d);
  const second = Math.round(fps);

  return (
    <section className="frame act" aria-label="モニター">
      <div className="tabs">
        <div className="tab">モニター</div>
      </div>
      <div ref={box} className="relative flex min-h-0 flex-1 items-center justify-center bg-surround">
        <div className="relative flex-none" style={{ width: w, height: h }}>
          <canvas ref={canvas} className="block bg-black" style={{ width: w, height: h }} role="img" aria-label={wipe ? "左がスイッチャーの収録、右が元素材" : "できあがりの絵"} />
          {wipe && (
            <>
              <i className={`absolute top-0 ${bad ? "w-0.5 bg-warn" : "w-px bg-white/40"}`} style={{ left: w / 2, height: h }} />
              <i className={`absolute -top-1 h-2 w-3 ${bad ? "bg-warn" : "bg-white"}`} style={{ left: w / 2 - 6, clipPath: "polygon(0 0,100% 0,50% 100%)" }} />
              <i className={`absolute -bottom-1 h-2 w-3 ${bad ? "bg-warn" : "bg-white"}`} style={{ left: w / 2 - 6, clipPath: "polygon(50% 0,100% 100%,0 100%)" }} />
            </>
          )}
          {waiting ? (
            <Cover w={w} half={wipe} title={file.state === "working" ? "同じ瞬間を探しています" : "順番を待っています"} text="音で当たりを付けて、絵で1コマまで詰めます。" />
          ) : (
            ready && !pair.right && <Cover w={w} half={wipe} title={sel.kind === "file" ? "ここは、この素材には写っていません" : "ここには映像がありません"} text={sel.kind === "file" ? "下のタイムラインで、明るい所を選ぶと見られます。" : ""} />
          )}
          {wipe && <Label className="left-2" shot={pair.left && { ...pair.left, name: "収録", time: clock.tc(show.origin + k) }} />}
          <Label className="right-2" shot={waiting ? null : pair.right && (pair.right.live ? { ...pair.right, name: "収録のまま" } : pair.right)} />
        </div>
      </div>
      <div className="@container flex h-[34px] flex-none items-center justify-between border-t border-line px-2 text-[12px] whitespace-nowrap">
        <div className="flex items-center gap-0.5">
          <IconButton n="wipe" label="左右で見くらべる（W）" on={wipe} onClick={() => setWipe(!wipe)} />
          <i className="mx-1.5 h-4 w-px bg-line" />
          <button type="button" className="ic txt @max-[570px]:hidden" title="1秒戻る（Shift＋←）" onClick={() => jump(k - second)}>
            −1秒
          </button>
          <IconButton n="back" label="1コマ戻る（←）" onClick={() => halt(k - 1)} />
          <IconButton n={playing ? "pause" : "play"} label={playing ? "止める（スペース）" : "再生（スペース）"} onClick={() => setPlaying(!playing)} />
          <IconButton n="fwd" label="1コマ進む（→）" onClick={() => halt(k + 1)} />
          <button type="button" className="ic txt @max-[570px]:hidden" title="1秒進む（Shift＋→）" onClick={() => jump(k + second)}>
            ＋1秒
          </button>
          <i className="mx-1.5 h-4 w-px bg-line" />
          <IconButton n="cutb" label="前のカット（↑）" onClick={() => cut(-1)} />
          <span className="min-w-14 text-center">
            {now + 1} / {cuts.length}
          </span>
          <IconButton n="cutf" label="次のカット（↓）" onClick={() => cut(1)} />
        </div>
        <div className={`flex items-center gap-0.5 ${move ? "" : "opacity-40"}`}>
          <span className="mr-1.5 text-sub @max-[570px]:hidden">元素材をずらす</span>
          <IconButton n="left2" label="1秒前へ（Alt＋Shift＋←）" disabled={!move} onClick={() => step(-second)} />
          <IconButton n="left" label="1コマ前へ（Alt＋←）" disabled={!move} onClick={() => step(-1)} />
          <span className="min-w-16 text-center">{move ? `${move.shift > 0 ? "＋" : move.shift < 0 ? "−" : ""}${Math.abs(move.shift)}コマ` : "–"}</span>
          <IconButton n="right" label="1コマ後ろへ（Alt＋→）" disabled={!move} onClick={() => step(1)} />
          <IconButton n="right2" label="1秒後ろへ（Alt＋Shift＋→）" disabled={!move} onClick={() => step(second)} />
        </div>
      </div>
    </section>
  );
}

function Label({ shot, className }: { shot: { name: string; time: string } | null; className: string }) {
  if (!shot) return null;
  return (
    <span className={`plate absolute bottom-2 ${className}`}>
      <span className="truncate">{shot.name}</span>
      <span className="font-mono">{shot.time}</span>
    </span>
  );
}

function Cover({ w, half, title, text }: { w: number; half: boolean; title: string; text: string }) {
  return (
    <div className="absolute top-0 right-0 bottom-0 flex flex-col items-center justify-center gap-1 bg-black px-6 text-center" style={{ width: half ? w / 2 - 1 : w }}>
      <span className="text-[15px] font-semibold">{title}</span>
      {text && <span className="hint">{text}</span>}
    </div>
  );
}
