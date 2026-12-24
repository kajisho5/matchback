import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { type File, type Lanes, type Pair, type Sel, type Show, type To, type View, api, useLanes, useView, useWave } from "./api";
import { fpsOf } from "./clock";
import { type Act, next, ready, settled, usable } from "./next";
import { AnywayDialog, TroubleDialog, WroteDialog } from "./parts/Dialogs";
import { Monitor } from "./parts/Monitor";
import { NextLine } from "./parts/NextLine";
import { Properties } from "./parts/Properties";
import { Sources } from "./parts/Sources";
import { Start } from "./parts/Start";
import { QuietBar, StatusBar } from "./parts/StatusBar";
import { Timeline } from "./parts/Timeline";

const MAC = navigator.userAgent.includes("Mac");
/** タイムラインのうち、カメラの段を除いた高さ */
const HEIGHT = 124;
const VIDEO = ["mov", "mp4", "mxf", "m4v", "mts", "m2ts", "avi", "mkv"];

export function App() {
  const view = useView();
  const lanes = useLanes();
  const show = view.show;
  const [over, setOver] = useState(false);

  // どこに落としても受け取る。スイッチャーの収録か元素材かは、中身で見分ける
  useEffect(() => {
    const off = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setOver(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop") api.put(payload.paths);
    });
    return () => void off.then((f) => f());
  }, []);

  useEffect(() => {
    void getCurrentWindow().setTitle(show ? (MAC ? show.name : `${show.name} - matchback`) : "matchback");
  }, [show?.name]);

  return (
    <div className="flex h-full flex-col gap-1.5 px-1.5">
      {MAC ? (
        <header data-tauri-drag-region className="-mx-1.5 -mb-1.5 flex h-8 flex-none items-center justify-center font-medium text-sub">
          <span className="pointer-events-none max-w-[60%] truncate">{show?.name ?? "matchback"}</span>
        </header>
      ) : (
        <span className="h-0 flex-none" />
      )}
      {show ? <Bench key={show.generation} view={view} show={show} lanes={lanes} over={over} /> : <Empty view={view} over={over} />}
    </div>
  );
}

function Empty({ view, over }: { view: View; over: boolean }) {
  const act = (a: Act) => a === "pick" && void pick(true);
  useMenu({ folder: () => void pick(true) });
  useEffect(() => api.writable(false), []);
  return (
    <>
      <NextLine next={next(view, "open", null)} view={view} act={act} />
      <Start over={over} held={view.held} pick={() => void pick(true)} />
      <QuietBar />
      {view.trouble && <TroubleDialog trouble={view.trouble} act={act} />}
    </>
  );
}

async function pick(folder: boolean) {
  const got = await open({ directory: folder, multiple: true, title: folder ? "フォルダを選ぶ" : "動画を選ぶ", filters: folder ? undefined : [{ name: "動画", extensions: VIDEO }] });
  if (got) api.put(Array.isArray(got) ? got : [got]);
}

/** Macの画面上端のメニューから */
function useMenu(on: Record<string, () => void>) {
  const now = useRef(on);
  now.current = on;
  useEffect(() => {
    const off = listen<string>("menu", (e) => now.current[e.payload]?.());
    return () => void off.then((f) => f());
  }, []);
}

/** その素材を見るのにいちばんいい所。本線に映っている、いちばん長い区間の真ん中 */
export function bestSpot(f: File, lanes: Lanes, show: Show): number {
  const mine = (f.camera !== null ? (lanes.cameras[f.camera] ?? []) : []).filter((b) => b.file === f.id);
  const cuts = show.cuts.map((c, i) => ({ a: c, b: show.cuts[i + 1] ?? show.total, cam: show.shots[i] }));
  let best: [number, number] | null = null;
  for (const c of cuts) {
    if (c.cam !== f.camera) continue;
    for (const b of mine) {
      const [a, e] = [Math.max(b.a, c.a), Math.min(b.b, c.b)];
      if (e > a && (!best || e - a > best[1] - best[0])) best = [a, e];
    }
  }
  const [a, b] = best ?? (f.span ? [Math.max(0, f.span[0]), Math.min(show.total, f.span[1])] : [0, show.total]);
  return Math.max(0, Math.min(show.total - 1, Math.floor((a + b) / 2)));
}

function Bench({ view, show, lanes, over }: { view: View; show: Show; lanes: Lanes; over: boolean }) {
  const wave = useWave();
  const [sel, setSel] = useState<Sel>({ kind: "air" });
  const [k, setK] = useState(() => Math.floor(show.total / 2));
  /** いまモニターに出ている、左右の絵の素性 */
  const [pair, setPair] = useState<Pair>({ left: null, right: null });
  const [playing, setPlaying] = useState(false);
  /** 再生中に場所を動かしたら増える。モニターは、その場所から再生し直す */
  const [cue, setCue] = useState(0);
  const [wipe, setWipe] = useState(true);
  const [split, setSplit] = useState(0.5);
  /** 最後に押したパネル。名前に黄色の線を付ける */
  const [front, setFront] = useState("monitor");
  const [to, setTo] = useState<To>("open");
  const [anyway, setAnyway] = useState(false);
  const [wrote, setWrote] = useState<{ kind: "premiere" | "fcpxml"; path: string } | null>(null);
  /** 作業を追いかけて、見る物を自動で替える。人が何かを選んだら、終わるまで追わない */
  const follow = useRef(true);

  const seek = useCallback((n: number) => setK(Math.max(0, Math.min(show.total - 1, Math.round(n)))), [show.total]);
  const jump = useCallback((n: number) => (seek(n), setCue((c) => c + 1)), [seek]);
  const halt = useCallback((n: number) => (seek(n), setPlaying(false)), [seek]);
  const choose = useCallback((s: Sel) => {
    follow.current = false;
    setSel((o) => (JSON.stringify(o) === JSON.stringify(s) ? o : s));
  }, []);

  const latest = useRef({ view, lanes, k });
  latest.current = { view, lanes, k };
  /** 素材を選ぶ。いまの場所に写っていなければ、写っている所へ移る */
  const bring = useCallback(
    (id: number) => {
      setSel((o) => (o.kind === "file" && o.id === id ? o : { kind: "file", id }));
      const now = latest.current;
      const f = now.view.files.find((x) => x.id === id);
      if (f?.span && (now.k < f.span[0] || now.k >= f.span[1])) jump(bestSpot(f, now.lanes, show));
    },
    [jump, show],
  );
  const openFile = (id: number) => {
    follow.current = false;
    bring(id);
  };
  const openName = (name: string) => {
    const f = view.files.find((x) => x.name === name);
    if (f) openFile(f.id);
  };

  // 外した素材を選んだままにしない
  useEffect(() => {
    if (sel.kind === "file" && !view.files.some((f) => f.id === sel.id)) setSel({ kind: "air" });
  }, [view.files, sel]);

  // 合わせている素材を追いかけ、終わったら、人が決める所か、できあがりを見せる
  const job = view.job?.file ?? null;
  const busy = view.job !== null || (!view.paused && view.files.some((f) => usable(f) && !settled(f) && f.state !== "undecided"));
  const was = useRef(false);
  useEffect(() => {
    if (job !== null && follow.current) setSel({ kind: "file", id: job });
  }, [job]);
  useEffect(() => {
    if (busy) {
      was.current = true;
      return;
    }
    if (!was.current) return;
    was.current = false;
    const tell = setTimeout(() => {
      const { view: v, lanes: l } = latest.current;
      const it = v.files.find((f) => f.used && f.state === "undecided");
      if (follow.current || it) {
        if (it) {
          setSel({ kind: "file", id: it.id });
          setK(bestSpot(it, l, v.show!));
        } else setSel({ kind: "air" });
      }
      follow.current = true;
      api.look();
    }, 120);
    return () => clearTimeout(tell);
  }, [busy]);

  // DaVinciで何が開いているかは、この窓に戻ってきたときに見直す
  useEffect(() => {
    const look = () => document.visibilityState === "visible" && api.look();
    look();
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, []);

  const chosen = sel.kind === "file" ? sel.id : null;
  const line = useMemo(() => next(view, to, chosen), [view, to, chosen]);
  const writable = ready(line);
  useEffect(() => api.writable(writable), [writable]);

  const write = async (kind: "premiere" | "fcpxml") => {
    const path = await save({ title: "書き出す場所", defaultPath: `${show.name} 元素材${kind === "premiere" ? "（Premiere）.xml" : ".fcpxml"}`, filters: [kind === "premiere" ? { name: "Premiere用のXML", extensions: ["xml"] } : { name: "DaVinci用のFCPXML", extensions: ["fcpxml"] }] });
    if (!path) return;
    // 書けなかったときは、Rust側が理由を知らせの窓に出す
    await api.write(kind, path).then(
      () => setWrote({ kind, path }),
      () => {},
    );
  };
  const send = () => {
    const d = view.davinci;
    const add = to === "open" && d?.state === "open" && d.project !== null;
    api.send(add ? "open" : "new", add && d.project ? d.project : null);
  };
  const act = (a: Act, file?: number) => {
    switch (a) {
      case "pick":
        return void pick(true);
      case "pause":
        return api.pause();
      case "resume":
        return api.resume();
      case "decide":
        return file !== undefined && api.decide(file);
      case "drop":
        return file !== undefined && api.use(file, false);
      case "relocate":
        return void open({ title: "素材の場所を選ぶ", filters: [{ name: "動画", extensions: VIDEO }] }).then((p) => p && file !== undefined && api.relocate(file, p));
      case "send":
        return send();
      case "send-anyway":
        return setAnyway(true);
      case "to-new":
        return setTo("new");
      case "to-open":
        return setTo("open");
      case "stop":
        return api.stopSending();
      default:
        return void write(a);
    }
  };
  useMenu({ folder: () => void pick(true), premiere: () => void write("premiere"), fcpxml: () => void write("fcpxml") });

  // 決める相手が選ばれていないときに「この位置で決める」を押させない
  useEffect(() => {
    if (line.mark === "次は" && line.file !== undefined && chosen === null && follow.current) bring(line.file);
  }, [line.file, line.mark, chosen]); // eslint-disable-line

  const cut = (d: -1 | 1) => {
    const i = show.cuts.findLastIndex((c) => c <= k);
    const at = d > 0 ? show.cuts[i + 1] : k > show.cuts[i] + (playing ? fpsOf(show) / 2 : 0) ? show.cuts[i] : show.cuts[i - 1];
    if (at !== undefined) jump(at);
  };
  const file = view.files.find((f) => f.id === chosen);
  useKeys({
    space: () => setPlaying((p) => !p),
    move: (d, big, alt) => {
      const n = d * (big ? Math.round(fpsOf(show)) : 1);
      if (alt) file?.span && api.nudge(file.id, n);
      else if (big) jump(k + n);
      else halt(k + n);
    },
    cut,
    wipe: () => setWipe((x) => !x),
    ends: (d) => halt(d < 0 ? 0 : show.total - 1),
  });

  const upper = useRef<HTMLDivElement>(null);
  const columns = useColumns(upper, show.width / show.height);
  const touch = (e: React.PointerEvent) => {
    const p = (e.target as Element).closest<HTMLElement>("[data-panel]")?.dataset.panel;
    if (p) setFront(p);
  };
  const seen = pair.right && !pair.right.live ? pair.right : null;

  return (
    <>
      <NextLine next={line} view={view} act={act} />
      <div ref={upper} onPointerDownCapture={touch} className={`grid min-h-0 flex-1 gap-1.5 rounded-[10px] ${over ? "outline outline-1 outline-active" : ""}`} style={{ gridTemplateColumns: columns }}>
        <Sources view={view} lanes={lanes} sel={sel} act={front === "sources"} choose={choose} open={openFile} go={jump} pick={(folder) => void pick(folder)} />
        <Monitor view={view} sel={sel} k={k} seek={seek} jump={jump} halt={halt} cut={cut} cue={cue} pair={pair} setPair={setPair} playing={playing} setPlaying={setPlaying} wipe={wipe} setWipe={setWipe} split={split} setSplit={setSplit} act={front === "monitor"} choose={choose} open={openFile} find={() => file && jump(bestSpot(file, lanes, show))} />
        <Properties view={view} lanes={lanes} sel={sel} act={front === "props"} />
      </div>
      {/* カメラが増えたら、窓の4割までタイムラインを高くする */}
      <div onPointerDownCapture={touch} className="flex flex-none flex-col [&>section]:flex-1" style={{ height: `min(${HEIGHT + 44 * show.cameras.length}px, 40.5vh)` }}>
        <Timeline view={view} lanes={lanes} wave={wave} sel={sel} choose={choose} k={k} seek={halt} playing={playing} act={front === "timeline"} inside={seen && { time: seen.time, press: () => openFile(Number(seen.key.slice(1))) }} />
      </div>
      <StatusBar view={view} lanes={lanes} k={k} sel={sel} choose={choose} openFile={openFile} go={jump} />
      {view.trouble && <TroubleDialog trouble={view.trouble} act={act} open={openName} />}
      {anyway && <AnywayDialog names={view.files.filter((f) => f.used && f.state === "undecided").map((f) => f.name)} close={() => setAnyway(false)} send={send} open={openName} />}
      {wrote && <WroteDialog {...wrote} close={() => setWrote(null)} />}
    </>
  );
}

/** 左・モニター・右の幅。モニターの絵がすき間なく収まる幅にして、残りを左右で分ける */
function useColumns(ref: React.RefObject<HTMLDivElement | null>, ratio: number): string {
  const [size, setSize] = useState<[number, number]>([1428, 482]);
  useLayoutEffect(() => {
    const el = ref.current!;
    const fit = () => setSize([el.clientWidth, el.clientHeight]);
    fit();
    const o = new ResizeObserver(fit);
    o.observe(el);
    return () => o.disconnect();
  }, [ref]);
  const rest = size[0] - 12 - Math.max(0, (size[1] - 74) * ratio + 10);
  const within = (x: number, a: number, b: number) => Math.round(Math.max(a, Math.min(b, x)));
  return `${within(rest * 0.526, 300, 420)}px minmax(0, 1fr) ${within(rest * 0.474, 290, 378)}px`;
}

type Keys = { space: () => void; move: (d: -1 | 1, big: boolean, alt: boolean) => void; cut: (d: -1 | 1) => void; wipe: () => void; ends: (d: -1 | 1) => void };

function useKeys(on: Keys) {
  const now = useRef(on);
  now.current = on;
  useEffect(() => {
    const root = document.documentElement;
    const f = (e: KeyboardEvent) => {
      // Tabで動いている間だけ、選んでいる所に輪を出す
      if (e.key === "Tab") root.dataset.keys = "";
      const t = e.target as HTMLElement;
      if (e.isComposing || e.ctrlKey || e.metaKey || t.matches("input:not([type=checkbox]), textarea, select")) return;
      const k = now.current;
      const run: Record<string, () => void> = {
        Space: k.space,
        ArrowLeft: () => k.move(-1, e.shiftKey, e.altKey),
        ArrowRight: () => k.move(1, e.shiftKey, e.altKey),
        ArrowUp: () => k.cut(-1),
        ArrowDown: () => k.cut(1),
        KeyW: k.wipe,
        Home: () => k.ends(-1),
        End: () => k.ends(1),
      };
      const go = run[e.code];
      if (!go) return;
      // Tabで選んだボタンに居るときのスペースは、そのボタンを押す。マウスで押した後のスペースは、いつでも再生
      if (e.code === "Space" && "keys" in root.dataset && t.matches("button, input")) return;
      e.preventDefault();
      go();
    };
    const point = () => delete root.dataset.keys;
    window.addEventListener("keydown", f);
    window.addEventListener("pointerdown", point);
    return () => {
      window.removeEventListener("keydown", f);
      window.removeEventListener("pointerdown", point);
    };
  }, []);
}
