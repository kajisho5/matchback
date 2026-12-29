// Rust側（src-tauri）との受け渡し。形は src-tauri/src/view.rs と desk.rs に合わせる。
import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useSyncExternalStore } from "react";
import type { Rate } from "./clock";
import type { Menu } from "./menu";
import { type Lang, type Text, lang, speak } from "./words";

/** 元素材に替わった所、ISO収録のままの所、要確認の所 */
export type Fill = "original" | "live" | "undecided";
export type Bar = { a: number; b: number; fill: Fill; file: number | null };
export type Lanes = { rev: number; cameras: Record<string, Bar[]>; air: Bar[] };

export type Layout = "separate" | "embedded" | "tracks";
export type ExportAudio = "pgm" | "originals" | "both" | "wav" | "iso";

export type Show = Rate & {
  generation: number;
  pictures?: number;
  name: string;
  root: string;
  drop: boolean;
  /** ISO収録が無く、PGM収録だけを手がかりにしている */
  bare: boolean;
  origin: number;
  total: number;
  width: number;
  height: number;
  cameras: { n: number; name: string }[];
  /** カットの始まりと、そこでPGMに出るカメラ */
  cuts: number[];
  shots: (number | null)[];
  /** PGMの音声があるか */
  sound: boolean;
  audio_cameras: number;
  wav_cameras: number;
  iso_cameras: number;
  notes: Text[];
};

export type FileState = "reading" | "waiting" | "working" | "matched" | "hand" | "undecided" | "failed" | "gone";

export type Info = Rate & { width: number; height: number; seconds: number; sound: boolean; uneven: boolean; interlaced: boolean; tc: string | null };

export type File = {
  id: number;
  name: string;
  path: string;
  camera: number | null;
  state: FileState;
  note: Text;
  used: boolean;
  info: Info | null;
  span: [number, number] | null;
  shift: number;
  points: number;
  worst: number | null;
  drift: number | null;
  slips: [number, number];
  overlap: number;
};

export type DaVinci =
  | { state: "missing" | "closed" | "silent" }
  | { state: "open"; version: string; project: string | null; fps: string; rendering: boolean };

export type Step = "opening" | "rendering" | "window" | "asking" | "loading" | { checking: { done: number; total: number } };

export type SendProblem =
  | { why: "cancelled" | "missing" | "refused" | "quit" | "stuck" | "unsaved" }
  | { why: "changed"; now: string }
  | { why: "cannot_save"; project: string }
  | { why: "cannot_open"; files: string[] }
  | { why: "failed"; project: string; detail: Text };

export type Trouble = { kind: "show" | "prepare" | "cuts" | "export" | "audio" | "project"; detail: Text } | { kind: "update" | "newest"; detail: string } | { kind: "empty" } | { kind: "update_read_only"; detail: "copy" | "open" | "manual" } | { kind: "send"; detail: SendProblem };

export type View = {
  rev: number;
  opening: boolean;
  /** ISO収録より先に入れられて、預かっている元素材の数 */
  held: number;
  /** 別の物を開く前に、いまの作業をどうするかを聞く */
  ask: boolean;
  show: Show | null;
  files: File[];
  lanes: number;
  job: { file: number | null; part: number } | null;
  paused: boolean;
  ready: boolean;
  /** カットをまだ見つけ終えていない（PGM収録だけのとき） */
  cutting: boolean;
  davinci: DaVinci | null;
  sending: Step | null;
  sent: { project: string; timeline: string } | null;
  changed: boolean;
  trouble: Trouble | null;
  update: { checking: boolean; installing: boolean; version: string | null; part: number | null };
  /** 開いているプロジェクトファイル。dirty は、保存したあとで変わったか */
  project: { path: string; dirty: boolean } | null;
  undo: boolean;
  redo: boolean;
};

/** 最近使った物。place は、プロジェクトファイルか、収録のフォルダ */
export type Recent = { name: string; root: string; place: string; clips: number; at: number; here: boolean };
export type Prefs = { lang: "auto" | Lang; check: boolean };

export type Sel = { kind: "air" } | { kind: "camera"; n: number } | { kind: "file"; id: number };
export type Shot = { key: string; frame: number; name: string; time: string; live: boolean };
export type Pair = { left: Shot | null; right: Shot | null };
export type To = "open" | "new";

const EMPTY: View = { rev: -1, opening: false, held: 0, ask: false, show: null, files: [], lanes: 0, job: null, paused: false, ready: false, cutting: false, davinci: null, sending: null, sent: null, changed: false, trouble: null, update: { checking: false, installing: false, version: null, part: null }, project: null, undo: false, redo: false };
const NONE: Lanes = { rev: 0, cameras: {}, air: [] };

let view = EMPTY;
let lanes = NONE;
let wave = new Uint8Array();
let waveOf = "";
let prefs: Prefs = { lang: "auto", check: true };
/** このパソコンの言葉 */
let system = navigator.language;
const ears = new Set<() => void>();
const ring = () => ears.forEach((f) => f());

function take(v: View) {
  if (v.rev < view.rev) return;
  view = v;
  speak(lang, v.show?.bare ?? false);
  if (v.lanes !== lanes.rev) {
    void invoke<Lanes>("lanes").then((l) => {
      if (l.rev >= lanes.rev || l.rev === view.lanes) {
        lanes = l;
        ring();
      }
    });
  }
  // 音の波は、聞き終えたときに1回だけ取り寄せる
  const of = v.show && v.ready ? `${v.show.generation}` : "";
  if (of !== waveOf) {
    waveOf = of;
    wave = new Uint8Array();
    if (of) void invoke<ArrayBuffer>("wave").then((b) => ((wave = new Uint8Array(b)), ring()));
  }
  ring();
}

function set(p: Prefs) {
  prefs = p;
  speak(p.lang === "auto" ? (system.startsWith("ja") ? "ja" : "en") : p.lang);
  document.documentElement.lang = lang;
  ring();
}

/** 設定を読み、替わったら追いかける。画面の言葉は、ここで決まる */
export async function settle() {
  // 設定を読めなかったときも、ブラウザの部品が知っている言葉で出す
  set(prefs);
  await listen<Prefs>("prefs", (e) => set(e.payload));
  const [p, os] = await invoke<[Prefs, string]>("prefs");
  system = os || system;
  set(p);
}

export async function start() {
  await listen<View>("view", (e) => take(e.payload));
  take(await invoke<View>("view"));
}

const on = (f: () => void) => (ears.add(f), () => void ears.delete(f));
export const useView = () => useSyncExternalStore(on, () => view);
export const useLanes = () => useSyncExternalStore(on, () => lanes);
export const useWave = () => useSyncExternalStore(on, () => wave);
export const usePrefs = () => useSyncExternalStore(on, () => prefs);
/** 言葉が替わったら描き直す。中の部品も一緒に描き直されるので、いちばん外側で1回使えば足りる */
export const useLang = () => useSyncExternalStore(on, () => lang);

const say = (name: string, args?: Record<string, unknown>) => void invoke(name, args);

export const api = {
  /** left は「スイッチャーの収録」の枠に入れたとき。動画なら、PGM収録とみなす */
  put: (paths: string[], left = false) => paths.length > 0 && say("put", { paths, left }),
  answer: (go: boolean) => say("answer", { go }),
  remove: (id: number) => say("remove", { id }),
  relocate: (id: number, path: string) => say("relocate", { id, path }),
  pause: () => say("pause"),
  resume: () => say("resume"),
  retry: (id: number) => say("retry", { id }),
  use: (id: number, used: boolean) => say("use_file", { id, used }),
  camera: (id: number, camera: number) => say("set_camera", { id, camera }),
  nudge: (id: number, by: number) => say("nudge", { id, by }),
  startAt: (id: number, at: number) => say("start_at", { id, at }),
  decide: (id: number) => say("decide", { id }),
  look: () => say("look"),
  send: (to: To, expect: string | null, audio: ExportAudio, layout: Layout) => say("send", { to, expect, audio, layout, en: lang === "en" }),
  stopSending: () => say("stop_sending"),
  write: (kind: "premiere" | "fcpxml", path: string, audio: ExportAudio, layout: Layout, progress: (part: number) => void) => {
    const channel = new Channel<number>(progress);
    return invoke<void>("write", { kind, path, audio, layout, en: lang === "en", channel });
  },
  /** 保存できたら true。path が無ければ、開いているファイルに上書きする */
  save: (path?: string) => invoke<boolean>("save", { path }),
  closeShow: () => say("close_show"),
  step: (back: boolean) => say("step", { back }),
  recents: () => invoke<Recent[]>("recents"),
  openRecent: (r: Recent) => say("open_recent", { root: r.root, place: r.place }),
  forgetRecents: () => invoke<void>("forget_recents"),
  setPrefs: (prefs: Prefs) => say("set_prefs", { prefs }),
  cacheSize: () => invoke<number>("cache_size"),
  clearCache: () => invoke<void>("clear_cache"),
  version: () => invoke<string>("version"),
  page: (name: "home" | "releases" | "report") => say("page", { name, en: lang === "en" }),
  licenses: () => say("licenses"),
  help: (title: string, section: string) => say("help", { title, section }),
  /** Macの画面上端のメニュー。Windowsでは何もしない */
  menu: (menus: Menu[]) => say("menu", { menus }),
  showLog: () => say("show_log"),
  checkUpdate: () => say("check_update"),
  quit: () => say("quit"),
  closeTrouble: () => say("close_trouble"),
  reveal: (path: string) => say("reveal", { path }),
  installUpdate: () => say("install_update"),
  pair: (sel: Sel, k: number) => invoke<Pair>("pair", { sel, k }),
  play: (sel: Sel, from: number, width: number, height: number, out: Channel<ArrayBuffer>) => say("play", { sel, from, width, height, out }),
  playing: (k: number) => say("playing", { k }),
  halt: () => say("halt"),
};

/** 1フレームの絵の場所。素材の番号は本番ごとに振り直すので、世代も付けて取り違えを防ぐ */
export const frameUrl = (shot: Shot, w: number, h: number) => `${convertFileSrc("", "pic")}f/${shot.key}/${shot.frame}/${w}x${h}`;
export const thumbUrl = (cam: number, frame: number, h: number, gray: boolean) => `${convertFileSrc("", "pic")}t/${cam}/${frame}/${h}${gray ? "g" : ""}`;
