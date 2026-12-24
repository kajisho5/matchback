// Rust側（src-tauri）との受け渡し。形は src-tauri/src/view.rs と desk.rs に合わせる。
import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useSyncExternalStore } from "react";
import type { Rate } from "./clock";

/** 元素材に替わった所、スイッチャーの収録のままの所、決まっていない所 */
export type Fill = "original" | "live" | "undecided";
export type Bar = { a: number; b: number; fill: Fill; file: number | null };
export type Lanes = { rev: number; cameras: Record<string, Bar[]>; air: Bar[] };

export type Show = Rate & {
  generation: number;
  name: string;
  root: string;
  drop: boolean;
  origin: number;
  total: number;
  width: number;
  height: number;
  cameras: { n: number; name: string }[];
  /** カットの始まりと、そこで本線に映るカメラ */
  cuts: number[];
  shots: (number | null)[];
  notes: string[];
};

export type FileState = "reading" | "waiting" | "working" | "matched" | "hand" | "undecided" | "failed" | "gone";

export type Info = Rate & { width: number; height: number; seconds: number; sound: boolean; uneven: boolean; interlaced: boolean; tc: string | null };

export type File = {
  id: number;
  name: string;
  path: string;
  camera: number | null;
  state: FileState;
  note: string;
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

export type Step = "opening" | "rendering" | "window" | "asking" | "loading";

export type SendProblem =
  | { why: "cancelled" | "missing" | "refused" | "quit" | "stuck" | "unsaved" }
  | { why: "changed"; now: string }
  | { why: "cannot_save"; project: string }
  | { why: "cannot_open"; files: string[] }
  | { why: "failed"; project: string; detail: string };

export type Trouble = { kind: "show" | "prepare" | "export" | "update" | "newest"; detail: string } | { kind: "send"; detail: SendProblem };

export type View = {
  rev: number;
  opening: boolean;
  /** スイッチャーの収録より先に入れられて、預かっている元素材の数 */
  held: number;
  show: Show | null;
  files: File[];
  lanes: number;
  job: { file: number | null; part: number } | null;
  paused: boolean;
  ready: boolean;
  davinci: DaVinci | null;
  sending: Step | null;
  sent: { project: string; timeline: string } | null;
  changed: boolean;
  trouble: Trouble | null;
  update: { version: string | null; part: number | null };
};

export type Sel = { kind: "air" } | { kind: "camera"; n: number } | { kind: "file"; id: number };
export type Shot = { key: string; frame: number; name: string; time: string; live: boolean };
export type Pair = { left: Shot | null; right: Shot | null };
export type To = "open" | "new";

const EMPTY: View = { rev: -1, opening: false, held: 0, show: null, files: [], lanes: 0, job: null, paused: false, ready: false, davinci: null, sending: null, sent: null, changed: false, trouble: null, update: { version: null, part: null } };
const NONE: Lanes = { rev: 0, cameras: {}, air: [] };

let view = EMPTY;
let lanes = NONE;
let wave = new Uint8Array();
let waveOf = "";
const ears = new Set<() => void>();
const ring = () => ears.forEach((f) => f());

function take(v: View) {
  if (v.rev < view.rev) return;
  view = v;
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

export async function start() {
  await listen<View>("view", (e) => take(e.payload));
  take(await invoke<View>("view"));
}

const on = (f: () => void) => (ears.add(f), () => void ears.delete(f));
export const useView = () => useSyncExternalStore(on, () => view);
export const useLanes = () => useSyncExternalStore(on, () => lanes);
export const useWave = () => useSyncExternalStore(on, () => wave);

const say = (name: string, args?: Record<string, unknown>) => void invoke(name, args);

export const api = {
  put: (paths: string[]) => paths.length > 0 && say("put", { paths }),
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
  send: (to: To, expect: string | null) => say("send", { to, expect }),
  stopSending: () => say("stop_sending"),
  write: (kind: "premiere" | "fcpxml", path: string) => invoke<void>("write", { kind, path }),
  /** いま書き出せるか。Macのメニューの項目を、押せる・押せないに替える */
  writable: (on: boolean) => say("writable", { on }),
  closeTrouble: () => say("close_trouble"),
  reveal: (path: string) => say("reveal", { path }),
  installUpdate: () => say("install_update"),
  pair: (sel: Sel, k: number) => invoke<Pair>("pair", { sel, k }),
  play: (sel: Sel, from: number, width: number, height: number, out: Channel<ArrayBuffer>) => say("play", { sel, from, width, height, out }),
  playing: (k: number) => say("playing", { k }),
  halt: () => say("halt"),
};

/** 1コマの絵の場所。素材の番号は本番ごとに振り直すので、世代も付けて取り違えを防ぐ */
export const frameUrl = (shot: Shot, w: number, h: number) => `${convertFileSrc("", "pic")}f/${shot.key}/${shot.frame}/${w}x${h}`;
export const thumbUrl = (cam: number, frame: number, h: number, gray: boolean) => `${convertFileSrc("", "pic")}t/${cam}/${frame}/${h}${gray ? "g" : ""}`;
