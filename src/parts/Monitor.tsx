import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Pair, Sel, Shot, View } from "../api";
import { api, frameUrl } from "../api";
import { offset, Clock, fpsOf } from "../clock";
import { IconButton } from "../icons";
import { Playback } from "../playback";
import { t } from "../words";
import { Typed } from "./Typed";

type Picture = ImageBitmap | null;

/** 絵を1枚取り寄せる。少し前の物は手元に残しておく */
const cache = new Map<string, Promise<Picture>>();
function load(shot: Shot | null, w: number, h: number, generation: string): Promise<Picture> {
  if (!shot) return Promise.resolve(null);
  const url = frameUrl(shot, w, h);
  const key = `${generation} ${url}`;
  let p = cache.get(key);
  if (!p) {
    p = fetch(url)
      .then((r) => (r.ok ? r.blob() : Promise.reject(new Error("no picture"))))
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
  audio: AudioContext | null;
  setPlaying: (on: boolean) => void;
  wipe: boolean;
  setWipe: (on: boolean) => void;
  /** 左右の境目。左から何割の所か */
  split: number;
  setSplit: (at: number) => void;
  act: boolean;
  choose: (s: Sel) => void;
  open: (id: number) => void;
  /** 選んでいる素材が写っている所へ移る */
  find: () => void;
};

export function Monitor({ view, sel, k, seek, jump, halt, cut, cue, pair, setPair, audio, setPlaying, wipe, setWipe, split, setSplit, act, choose, open, find }: Props) {
  const playing = audio !== null;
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

  // 境目は、動かしても再生を止めないように、描くときに読む
  const how = useRef({ wipe, split });
  how.current = { wipe, split };
  const last = useRef<[Picture, Picture]>([null, null]);
  const paint = useCallback(
    (l: Picture, r: Picture) => {
      last.current = [l, r];
      const { wipe, split } = how.current;
      const c = canvas.current;
      if (!c) return;
      if (c.width !== pw || c.height !== ph) [c.width, c.height] = [pw, ph];
      const g = c.getContext("2d")!;
      g.fillStyle = "#000";
      g.fillRect(0, 0, pw, ph);
      const x = Math.round(pw * split);
      const side = (p: Picture, x: number, width: number) => {
        if (p) g.drawImage(p, (x / pw) * p.width, 0, (width / pw) * p.width, p.height, x, 0, width, ph);
      };
      if (wipe) {
        side(l, 0, x);
        side(r, x, pw - x);
      } else side(r ?? null, 0, pw);
    },
    [pw, ph],
  );
  useLayoutEffect(() => {
    if (!playing) paint(...last.current);
  }, [wipe, split]); // eslint-disable-line

  // 止まっているとき。続けて動かされたら、いちばん新しい所だけを取り寄せる
  const want = useRef(0);
  const pictures = `${show.generation}:${show.pictures}`;
  const placed = file ? `${file.camera} ${file.span?.[0]} ${file.shift}` : `${view.lanes}`;
  useEffect(() => {
    if (playing || w === 0) return;
    const me = ++want.current;
    let live = true;
    void api.pair(sel, k).then(async (p) => {
      if (!live) return;
      setPair(p);
      const got = await Promise.all([load(p.left, pw, ph, pictures), load(p.right, pw, ph, pictures)]);
      if (me === want.current) {
        paint(got[0], got[1]);
        setReady(true);
      }
    });
    return () => {
      live = false;
    };
  }, [k, sel, placed, playing, pw, ph, w, paint, pictures, setPair]);

  // 再生
  const at = useRef(k);
  at.current = k;
  useEffect(() => {
    if (!audio || w === 0) return;
    let asked = 0;
    const big = Math.min(pw, 1280);
    const p = new Playback(
      audio,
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
  }, [audio, cue, sel, w, pw, ph, paint, fps, show.total, show.width, show.height, seek, setPair, setPlaying]);

  const cuts = show.cuts;
  const now = cuts.findLastIndex((c) => c <= k);
  const waiting = file && (file.state === "waiting" || file.state === "working" || file.state === "reading");
  const move = file && file.span !== null && !waiting ? file : undefined;
  const step = (d: number) => move && api.nudge(move.id, d);
  const second = Math.round(fps);
  const say = t.monitor;
  const why = !file ? say.offWhy.none : waiting ? say.offWhy.busy : say.offWhy.nowhere;
  const nothing = file?.state === "gone" ? say.offline : file?.state === "failed" ? say.failed : file ? say.outside : say.empty;
  const x = Math.round(w * split);
  /** 絵を押したら、再生か停止 */
  const toggle = () => setPlaying(!playing);
  /** 札を押したら、その絵の出どころを選ぶ。番号の付け方は src-tauri/src/picture.rs */
  const from = (shot: Shot | null) => {
    const n = Number.parseInt(shot?.key.slice(1) ?? "", 10);
    if (shot?.key[0] === "f") open(n);
    else choose(shot?.key[0] === "i" ? { kind: "camera", n } : { kind: "air" });
  };

  return (
    <section className={`frame ${act ? "act" : ""}`} data-panel="monitor" aria-label={say.title}>
      <div className="tabs">
        <div className="tab">{say.title}</div>
      </div>
      <div ref={box} className="relative flex min-h-0 flex-1 items-center justify-center bg-surround">
        <div className="relative flex-none" style={{ width: w, height: h }}>
          <canvas ref={canvas} className="block bg-black" style={{ width: w, height: h }} role="img" aria-label={say.label(wipe)} onClick={toggle} />
          {waiting ? (
            <Cover room={wipe ? w - x : w} title={file.state === "working" ? say.searching : say.waiting} text={say.searchingHint} press={toggle} />
          ) : (
            ready && !pair.right && <Cover room={wipe ? w - x : w} title={nothing} find={file?.span ? find : undefined} press={toggle} />
          )}
          {wipe && <Label side="left" room={x} shot={pair.left && { ...pair.left, name: pair.left.key[0] === "p" ? "PGM" : "ISO", time: clock.tc(show.origin + k) }} press={() => choose({ kind: "air" })} />}
          <Label side="right" room={wipe ? w - x : w} shot={waiting ? null : pair.right && (pair.right.live ? { ...pair.right, name: pair.right.key[0] === "p" ? "PGM" : say.still } : pair.right)} press={() => from(pair.right)} />
          {wipe && <Edge x={x} w={w} h={h} bad={bad} move={setSplit} />}
        </div>
      </div>
      <div className="@container flex h-[34px] flex-none items-center justify-between border-t border-line px-2 text-[12px] whitespace-nowrap">
        <div className="flex items-center gap-0.5">
          <IconButton n="wipe" label={say.wipe} on={wipe} onClick={() => setWipe(!wipe)} />
          <i className="mx-1.5 h-4 w-px bg-line" />
          <button type="button" className="ic txt @max-[570px]:hidden" title={say.backSec} onClick={() => jump(k - second)}>
            {say.backSecText}
          </button>
          <IconButton n="back" label={say.back} onClick={() => halt(k - 1)} />
          <IconButton n={playing ? "pause" : "play"} label={playing ? say.stop : say.play} onClick={toggle} />
          <IconButton n="fwd" label={say.fwd} onClick={() => halt(k + 1)} />
          <button type="button" className="ic txt @max-[570px]:hidden" title={say.fwdSec} onClick={() => jump(k + second)}>
            {say.fwdSecText}
          </button>
          <i className="mx-1.5 h-4 w-px bg-line" />
          <IconButton n="cutb" label={say.prev} onClick={() => cut(-1)} />
          <Typed
            className="text-center"
            show={`${now + 1} / ${cuts.length}`}
            value={`${now + 1}`}
            width={56}
            label={say.cut}
            hint={say.cutHint}
            put={(s) => {
              const n = Number.parseInt(s.normalize("NFKC"), 10);
              if (n >= 1) jump(cuts[Math.min(n, cuts.length) - 1]);
              return n >= 1;
            }}
          />
          <IconButton n="cutf" label={say.next} onClick={() => cut(1)} />
        </div>
        <div className={`flex items-center gap-0.5 ${move ? "" : "opacity-40"}`}>
          <span data-says className="mr-1.5 text-sub @max-[570px]:hidden">
            {say.offset}
          </span>
          <IconButton n="left2" className="@max-[420px]:hidden" label={say.nudge.secBack} why={why} disabled={!move} onClick={() => step(-second)} />
          <IconButton n="left" label={say.nudge.back} why={why} disabled={!move} onClick={() => step(-1)} />
          {move ? (
            <Typed
              className="text-center"
              show={t.frames(move.shift)}
              value={`${move.shift}`}
              width={64}
              label={say.offset}
              hint={say.offsetHint}
              put={(s) => {
                const n = offset(s);
                if (n === null || !Number.isSafeInteger(n - move.shift)) return false;
                api.nudge(move.id, n - move.shift);
                return true;
              }}
            />
          ) : (
            <span data-says className="min-w-16 text-center">
              –
            </span>
          )}
          <IconButton n="right" label={say.nudge.fwd} why={why} disabled={!move} onClick={() => step(1)} />
          <IconButton n="right2" className="@max-[420px]:hidden" label={say.nudge.secFwd} why={why} disabled={!move} onClick={() => step(second)} />
        </div>
      </div>
    </section>
  );
}

/** 絵の上の札。押すと、その絵の出どころを選ぶ */
function Label({ shot, side, room, press }: { shot: { name: string; time: string } | null; side: "left" | "right"; room: number; press: () => void }) {
  // 境目を寄せて場所が無くなったら、隣の絵にかからないように隠す
  if (!shot || room < 90) return null;
  return (
    <button type="button" className={`plate absolute bottom-2 ${side === "left" ? "left-2" : "right-2"}`} style={{ maxWidth: room - 16 }} title={t.monitor.pick} onClick={press}>
      <span className="truncate">{shot.name}</span>
      {/* 狭いときは名前だけにする。時刻は、タイムラインの左上にも出ている */}
      {room > 200 && <span className="font-mono">{shot.time}</span>}
    </button>
  );
}

/** 左右の境目。つかんで動かせる */
function Edge({ x, w, h, bad, move }: { x: number; w: number; h: number; bad: boolean; move: (at: number) => void }) {
  const from = useRef<number | null>(null);
  const color = bad ? "bg-warn" : "bg-white";
  return (
    <div
      className="group/edge absolute top-0 w-4 cursor-ew-resize"
      style={{ left: x - 8, height: h }}
      title={t.monitor.edge}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        from.current = e.clientX - x;
      }}
      onPointerMove={(e) => from.current !== null && move(Math.max(0.03, Math.min(0.97, (e.clientX - from.current) / w)))}
      onPointerUp={() => (from.current = null)}
      onPointerCancel={() => (from.current = null)}
      onDoubleClick={() => move(0.5)}
    >
      <i className={`absolute top-0 left-2 h-full group-hover/edge:opacity-100 ${bad ? "w-0.5 bg-warn" : "w-px bg-white opacity-40"}`} />
      <i className={`absolute -top-1 left-0.5 h-2 w-3 ${color}`} style={{ clipPath: "polygon(0 0,100% 0,50% 100%)" }} />
      <i className={`absolute -bottom-1 left-0.5 h-2 w-3 ${color}`} style={{ clipPath: "polygon(50% 0,100% 100%,0 100%)" }} />
    </div>
  );
}

function Cover({ room, title, text, find, press }: { room: number; title: string; text?: string; find?: () => void; press: () => void }) {
  return (
    <div className="absolute top-0 right-0 bottom-0 flex flex-col items-center justify-center gap-1 overflow-hidden bg-black px-3 text-center text-pretty" style={{ width: room }} onClick={press}>
      {/* 狭いとき、「同期位置を検索中」が1行に収まる大きさにする */}
      <span className="font-semibold" style={{ fontSize: Math.min(15, Math.max(12, (room - 24) / 11)) }}>
        {title}
      </span>
      {text && <span className="hint">{text}</span>}
      {find && (
        <button type="button" className="btn mt-2" onClick={(e) => (e.stopPropagation(), find())}>
          {t.monitor.find}
        </button>
      )}
    </div>
  );
}
