import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save as saveAs } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { type ExportAudio, type Layout, type File, type Lanes, type Pair, type Recent, type Sel, type Show, type To, type View, api, useLang, useLanes, useView, useWave } from "./api";
import { startAudio } from "./playback";
import { fpsOf } from "./clock";
import type { Commands } from "./menu";
import { type Do, blocked, next, settled, usable } from "./next";
import { Dialog } from "./parts/Dialog";
import { AboutDialog, AnywayDialog, AudioDialog, LeaveDialog, SettingsDialog, TroubleDialog, WroteDialog } from "./parts/Dialogs";
import { Monitor } from "./parts/Monitor";
import { Meter, NextLine } from "./parts/NextLine";
import { Properties } from "./parts/Properties";
import { Shell } from "./parts/Shell";
import { Sources } from "./parts/Sources";
import { Start } from "./parts/Start";
import { QuietBar, StatusBar } from "./parts/StatusBar";
import { Timeline, type Zoom } from "./parts/Timeline";
import { t } from "./words";

/** タイムラインのうち、カメラの段を除いた高さ */
const HEIGHT = 124;
/** 選べる動画。engine/src/folder.rs とそろえる。後ろの6つはカメラのRAWで、読めない理由を出すために選べるようにしてある */
const VIDEO = ["mov", "mp4", "mxf", "m4v", "mts", "m2ts", "m2t", "ts", "mpg", "avi", "mkv", "webm", "wmv", "3gp", "braw", "r3d", "crm", "ari", "arx", "nev"];
const PROJECT = "matchback";

/** 作業を片付けてからすること */
type Leave = "close" | "quit" | "update";

export function App() {
  useLang();
  const view = useView();
  const lanes = useLanes();
  const show = view.show;
  const [over, setOver] = useState(false);
  const [recents, reload] = useRecents(view);
  const [dialog, setDialog] = useState<"settings" | "about" | null>(null);
  const [leaving, setLeaving] = useState<Leave | null>(null);
  const [told, tell] = useTold();

  // どこに落としても受け取る。ISO収録か、元素材か、プロジェクトかは、中身で見分ける
  useEffect(() => {
    if (view.update.installing) return;
    const off = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setOver(payload.type === "enter" || payload.type === "over");
      // 最初の画面では、左がスイッチャーの収録、右が元素材。位置は、画面の拡大率を掛けた値で届く
      if (payload.type === "drop") api.put(payload.paths, payload.position.x / window.devicePixelRatio < window.innerWidth / 2);
    });
    return () => void off.then((f) => f());
  }, [view.update.installing]);

  const title = view.project?.path.replace(/^.*[\\/]/, "").replace(/\.matchback$/i, "") ?? show?.name ?? "matchback";
  /** 保存する。取りやめたか、書けなかったら false */
  const save = async (as = false): Promise<boolean> => {
    let path: string | undefined;
    if (as || !view.project) {
      const got = await saveAs({ title: t.pick.saveas, defaultPath: as && view.project ? view.project.path : `${title}.${PROJECT}`, filters: [{ name: t.pick.project, extensions: [PROJECT] }] });
      if (!got) return false;
      path = got;
    }
    const ok = await api.save(path);
    if (ok) tell(t.status.saved);
    return ok;
  };

  const go = { close: api.closeShow, quit: api.quit, update: api.installUpdate };
  const leave = (to: Leave) => {
    if (view.update.installing) return;
    if (view.sending || view.project?.dirty) setLeaving(to);
    else go[to]();
  };
  const latest = useRef(leave);
  latest.current = leave;
  useEffect(() => {
    const off = getCurrentWindow().onCloseRequested((e) => {
      e.preventDefault();
      latest.current("quit");
    });
    return () => void off.then((f) => f());
  }, []);

  const help = (section: string) => () => api.help(t.help.title, section);
  /** 何も入っていなくても使える項目 */
  const commands: Commands = {
    open: { run: () => void open({ title: t.pick.openProject, filters: [{ name: t.pick.project, extensions: [PROJECT] }] }).then((p) => p && api.put([p])) },
    folder: { run: () => void pick(true) },
    files: { run: () => void pick(false) },
    settings: { run: () => setDialog("settings") },
    about: { run: () => setDialog("about") },
    update: { run: api.checkUpdate },
    help: { run: help("start") },
    keys: { run: help("keys") },
    releases: { run: () => api.page("releases") },
    report: { run: () => api.page("report") },
    log: { run: api.showLog },
    forget: { run: () => void api.forgetRecents().then(reload) },
    quit: { run: () => leave("quit") },
    ...Object.fromEntries(recents.map((r, i) => [`recent:${i}`, { run: () => api.openRecent(r) }])),
  };
  const app = { view, over, recents, commands, title, told, save, leave };
  return (
    <>
      {show ? <Bench key={show.generation} {...app} show={show} lanes={lanes} /> : <Empty {...app} />}
      {view.update.installing && <Dialog close={() => {}} say={{ title: t.next.updating, body: <span className="flex items-center gap-2" data-says><Meter part={view.update.part} /></span>, buttons: [] }} />}
      {dialog === "settings" && <SettingsDialog close={() => setDialog(null)} />}
      {dialog === "about" && <AboutDialog close={() => setDialog(null)} />}
      {leaving && <LeaveDialog key={leaving} view={view} name={title} save={save} go={() => (setLeaving(null), go[leaving]())} cancel={() => setLeaving(null)} />}
      {view.ask && !leaving && <LeaveDialog view={view} name={title} save={save} go={() => api.answer(true)} cancel={() => api.answer(false)} />}
    </>
  );
}

type AppProps = { view: View; over: boolean; recents: Recent[]; commands: Commands; title: string; told: string | null; save: (as?: boolean) => Promise<boolean>; leave: (to: Leave) => void };

/** 最近使った物。開いたり、素材を足したりしたら読み直す */
function useRecents(view: View): [Recent[], () => void] {
  const [all, setAll] = useState<Recent[]>([]);
  const load = useCallback(() => void api.recents().then(setAll), []);
  useEffect(() => {
    load();
    // Rust側が書き終わるのを少し待って、もう1回
    const later = setTimeout(load, 500);
    window.addEventListener("focus", load);
    return () => {
      clearTimeout(later);
      window.removeEventListener("focus", load);
    };
  }, [view.show?.generation, view.show?.pictures, view.project?.path, view.files.length, load]);
  return [all, load];
}

/** 短い知らせ。少し出して消す */
function useTold(): [string | null, (text: string) => void] {
  const [text, setText] = useState<string | null>(null);
  const timer = useRef(0);
  return [
    text,
    (s) => {
      clearTimeout(timer.current);
      setText(s);
      timer.current = window.setTimeout(() => setText(null), 3000);
    },
  ];
}

function Empty({ view, over, recents, commands, title, leave }: AppProps) {
  const act = (a: Do) => (a === "pick" ? void pick(true, true) : a === "pick-pgm" && void pick(false, true));
  return (
    <Shell title={title} dirty={false} commands={commands} recents={recents}>
      <NextLine next={next(view, "open", null)} view={view} act={act} update={() => leave("update")} />
      <Start over={over} held={view.held} recents={recents} pick={(folder, left) => void pick(folder, left)} open={api.openRecent} clear={() => commands.forget?.run()} />
      <QuietBar />
      {view.trouble && <TroubleDialog trouble={view.trouble} act={act} />}
    </Shell>
  );
}

async function pick(folder: boolean, left = false) {
  const got = await open({ directory: folder, multiple: true, title: folder ? t.pick.folder : left ? t.pick.pgm : t.pick.files, filters: folder ? undefined : [{ name: t.pick.video, extensions: VIDEO }] });
  if (got) api.put(Array.isArray(got) ? got : [got], left);
}

/** その素材を見るのにいちばんいい所。PGMに出ている、いちばん長い区間の真ん中 */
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

function Bench({ view, show, lanes, over, recents, commands, title, told, save, leave }: AppProps & { show: Show; lanes: Lanes }) {
  const wave = useWave();
  const [sel, setSel] = useState<Sel>({ kind: "air" });
  const [k, setK] = useState(() => Math.floor(show.total / 2));
  /** いまモニターに出ている、左右の絵の素性 */
  const [pair, setPair] = useState<Pair>({ left: null, right: null });
  const [audio, setAudio] = useState<AudioContext | null>(null);
  const playing = audio !== null;
  const setPlaying = useCallback((on: boolean) => setAudio(on ? startAudio() : null), []);
  useEffect(() => () => { void audio?.close(); }, [audio]);
  /** 再生中に場所を動かしたら増える。モニターは、その場所から再生し直す */
  const [cue, setCue] = useState(0);
  const [wipe, setWipe] = useState(true);
  const [split, setSplit] = useState(0.5);
  /** 最後に押したパネル。名前に黄色の線を付ける */
  const [front, setFront] = useState("monitor");
  const [to, setTo] = useState<To>("open");
  const [output, setOutput] = useState<"send" | "premiere" | "fcpxml" | null>(null);
  const [lastLayout, setLastLayout] = useState<Layout>("separate");
  const [lastAudio, setLastAudio] = useState<{ davinci: ExportAudio; premiere: ExportAudio }>({ davinci: "both", premiere: "pgm" });
  const [anyway, setAnyway] = useState(false);
  const [writing, setWriting] = useState<number | null>(null);
  const [wrote, setWrote] = useState<{ kind: "premiere" | "fcpxml"; path: string } | null>(null);
  /** 作業を追いかけて、見る物を自動で替える。人が何かを選んだら、終わるまで追わない */
  const follow = useRef(true);

  const seek = useCallback((n: number) => setK(Math.max(0, Math.min(show.total - 1, Math.round(n)))), [show.total]);
  const jump = useCallback((n: number) => (seek(n), setCue((c) => c + 1)), [seek]);
  const halt = useCallback((n: number) => (seek(n), setPlaying(false)), [seek, setPlaying]);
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
  const busy = view.job !== null || (view.cutting && !view.paused) || (!view.paused && view.files.some((f) => usable(f) && !settled(f) && f.state !== "undecided"));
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
  const line = next(view, to, chosen);

  const write = async (kind: "premiere" | "fcpxml", mode: ExportAudio, layout: Layout) => {
    const path = await saveAs({ title: t.pick.export, defaultPath: (kind === "premiere" ? t.pick.premiereName : t.pick.fcpxmlName)(show.name), filters: [kind === "premiere" ? { name: "XML", extensions: ["xml"] } : { name: "FCPXML", extensions: ["fcpxml"] }] });
    if (!path) return;
    // 書けなかったときは、Rust側が理由を知らせの窓に出す
    setWriting(0);
    try {
      await api.write(kind, path, mode, layout, (part) => setWriting((old) => old === null ? null : part));
      setWrote({ kind, path });
    } catch {
      // 書き出しの失敗は TroubleDialog に出す
    } finally {
      setWriting(null);
    }
  };
  const deliver = (mode: ExportAudio, layout: Layout) => {
    if (!output) return;
    setOutput(null);
    if (Number(show.sound) + Number(!!show.audio_cameras) + Number(!!show.wav_cameras) + Number(!!show.iso_cameras) > 1) {
      setLastAudio((last) => ({ ...last, [output === "premiere" ? "premiere" : "davinci"]: mode }));
    }
    if (output !== "premiere") setLastLayout(layout);
    if (output !== "send") return void write(output, mode, layout);
    const d = view.davinci;
    const add = to === "open" && d?.state === "open" && d.project !== null;
    api.send(add ? "open" : "new", add && d.project ? d.project : null, mode, layout);
  };
  const act = (a: Do, file?: number) => {
    switch (a) {
      case "pick":
        return void pick(true);
      case "pick-pgm":
        return void pick(false, true);
      case "pause":
        return api.pause();
      case "resume":
        return api.resume();
      case "decide":
        return file !== undefined && api.decide(file);
      case "drop":
        return file !== undefined && api.use(file, false);
      case "relocate":
        return void open({ title: t.pick.relink, filters: [{ name: t.pick.video, extensions: VIDEO }] }).then((p) => p && file !== undefined && api.relocate(file, p));
      case "send-anyway":
        return setAnyway(true);
      case "to-new":
        return setTo("new");
      case "to-open":
        return setTo("open");
      case "stop":
        return api.stopSending();
      default:
        return setOutput(a);
    }
  };

  // 相手が選ばれていないときに「この位置で確定」を押させない
  useEffect(() => {
    if (line.mark === "next" && line.file !== undefined && chosen === null && follow.current) bring(line.file);
  }, [line.file, line.mark, chosen]); // eslint-disable-line

  const cut = (d: -1 | 1) => {
    const i = show.cuts.findLastIndex((c) => c <= k);
    const at = d > 0 ? show.cuts[i + 1] : k > show.cuts[i] + (playing ? fpsOf(show) / 2 : 0) ? show.cuts[i] : show.cuts[i - 1];
    if (at !== undefined) jump(at);
  };
  const file = view.files.find((f) => f.id === chosen);
  useKeys({
    space: () => setPlaying(!playing),
    move: (d, big, alt) => {
      const n = d * (big ? Math.round(fpsOf(show)) : 1);
      if (alt) file?.span && api.nudge(file.id, n);
      else if (big) jump(k + n);
      else halt(k + n);
    },
    cut,
    wipe: () => setWipe((x) => !x),
    ends: (d) => halt(d < 0 ? 0 : show.total - 1),
    zoom: (d) => zoomer.current?.by(d),
    remove: () => file && api.remove(file.id),
  });

  const zoomer = useRef<Zoom>(null);
  const [canZoom, setCanZoom] = useState({ out: false, into: true });
  const why = t.menu.why;
  const clip = file ? undefined : why.clip;
  const closed = view.sending ? t.dialog.leave : blocked(line);
  const mine: Commands = {
    ...commands,
    save: { run: () => void save() },
    saveas: { run: () => void save(true) },
    // 要確認の素材が残っていれば、「次は」のボタンと同じように、先に確かめる
    send: { run: () => act([...line.buttons, ...line.far].find((b) => b.act === "send" || b.act === "send-anyway")?.act ?? "send"), why: closed },
    fcpxml: { run: () => act("fcpxml"), why: closed },
    premiere: { run: () => act("premiere"), why: closed },
    close: { run: () => leave("close") },
    undo: { run: () => api.step(true), why: view.undo ? undefined : why.undo },
    redo: { run: () => api.step(false), why: view.redo ? undefined : why.redo },
    use: { run: () => file && api.use(file.id, !file.used), why: clip, on: file?.used ?? false },
    resync: { run: () => file && api.retry(file.id), why: clip ?? (file?.state === "gone" ? t.props.offline : file?.state === "failed" ? t.props.failed : undefined) },
    relink: { run: () => act("relocate", file?.id), why: clip },
    reveal: { run: () => file && api.reveal(file.path), why: clip ?? (file?.state === "gone" ? t.props.offline : undefined) },
    remove: { run: () => file && api.remove(file.id), why: clip },
    wipe: { run: () => setWipe((x) => !x), on: wipe },
    zoomin: { run: () => zoomer.current?.by(1), why: canZoom.into ? undefined : t.timeline.inWhy },
    zoomout: { run: () => zoomer.current?.by(-1), why: canZoom.out ? undefined : t.timeline.outWhy },
    zoomfit: { run: () => zoomer.current?.by(0), why: canZoom.out ? undefined : t.timeline.outWhy },
  };
  const now = useRef(mine);
  now.current = mine;

  const upper = useRef<HTMLDivElement>(null);
  const columns = useColumns(upper, show.width / show.height);
  const touch = (e: React.PointerEvent) => {
    const p = (e.target as Element).closest<HTMLElement>("[data-panel]")?.dataset.panel;
    if (p) setFront(p);
  };
  const seen = pair.right && !pair.right.live ? pair.right : null;

  return (
    <Shell title={title} dirty={view.project?.dirty === true} commands={mine} recents={recents}>
      <NextLine next={line} view={view} act={act} update={() => leave("update")} />
      <div ref={upper} onPointerDownCapture={touch} className={`grid min-h-0 flex-1 gap-1.5 rounded-[10px] ${over ? "outline outline-1 outline-active" : ""}`} style={{ gridTemplateColumns: columns }}>
        <Sources view={view} lanes={lanes} sel={sel} act={front === "sources"} choose={choose} open={openFile} go={jump} pick={(folder) => void pick(folder)} commands={now} />
        <Monitor view={view} sel={sel} k={k} seek={seek} jump={jump} halt={halt} cut={cut} cue={cue} pair={pair} setPair={setPair} audio={audio} setPlaying={setPlaying} wipe={wipe} setWipe={setWipe} split={split} setSplit={setSplit} act={front === "monitor"} choose={choose} open={openFile} find={() => file && jump(bestSpot(file, lanes, show))} />
        <Properties view={view} lanes={lanes} sel={sel} act={front === "props"} />
      </div>
      {/* カメラが増えたら、窓の4割までタイムラインを高くする */}
      <div onPointerDownCapture={touch} className="flex flex-none flex-col [&>section]:flex-1" style={{ height: `min(${HEIGHT + 44 * show.cameras.length}px, 40.5vh)` }}>
        <Timeline view={view} lanes={lanes} wave={wave} sel={sel} choose={choose} k={k} seek={halt} playing={playing} act={front === "timeline"} inside={seen && { time: seen.time, press: () => openFile(Number(seen.key.slice(1))) }} zoomer={zoomer} canZoom={(out, into) => setCanZoom({ out, into })} commands={now} />
      </div>
      <StatusBar view={view} lanes={lanes} k={k} sel={sel} choose={choose} openFile={openFile} go={jump} told={told} />
      {view.trouble && <TroubleDialog trouble={view.trouble} act={act} open={openName} />}
      {anyway && <AnywayDialog names={view.files.filter((f) => f.used && f.state === "undecided").map((f) => f.name)} close={() => setAnyway(false)} send={() => setOutput("send")} open={openName} />}
      {output && <AudioDialog show={show} initialLayout={lastLayout} output={output} initial={output === "premiere" ? lastAudio.premiere : lastAudio.davinci} deliver={deliver} close={() => setOutput(null)} />}
      {writing !== null && <Dialog close={() => {}} say={{ title: t.dialog.writing, body: <span className="flex items-center gap-2" data-says><Meter part={writing} /></span>, buttons: [] }} />}
      {wrote && <WroteDialog {...wrote} close={() => setWrote(null)} />}
    </Shell>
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

type Keys = { space: () => void; move: (d: -1 | 1, big: boolean, alt: boolean) => void; cut: (d: -1 | 1) => void; wipe: () => void; ends: (d: -1 | 1) => void; zoom: (d: -1 | 1) => void; remove: () => void };

function useKeys(on: Keys) {
  const now = useRef(on);
  now.current = on;
  useEffect(() => {
    const root = document.documentElement;
    const f = (e: KeyboardEvent) => {
      // Tabで動いている間だけ、選んでいる所に輪を出す
      if (e.key === "Tab") root.dataset.keys = "";
      const t = e.target as HTMLElement;
      if (document.querySelector("dialog[open]") || e.isComposing || e.ctrlKey || e.metaKey || t.matches("input:not([type=checkbox]), textarea, select")) return;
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
        Delete: k.remove,
        Backspace: k.remove,
        NumpadAdd: () => k.zoom(1),
        NumpadSubtract: () => k.zoom(-1),
      };
      // 「＋」と「−」の場所は、キーボードによって違う。日本語配列の「；」は「＋」と同じキー
      const go = run[e.code] ?? (["+", "=", ";"].includes(e.key) ? () => k.zoom(1) : e.key === "-" ? () => k.zoom(-1) : undefined);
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
