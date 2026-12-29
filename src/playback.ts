// モニターの再生。Rust側から流れてくる左右の絵と音を受け取り、音の時計に合わせて絵を選ぶ。
import { Channel } from "@tauri-apps/api/core";
import { type Sel, api } from "./api";

const SR = 48000;
const CHUNK = SR / 5;
/** これだけ絵がたまってから動かし始める */
const READY = 10;

/** 絵1枚。null は「絵なし」 */
type Picture = ImageBitmap | null;

type Item = { side: number; n: number; size: number; body: Uint8Array };

/** 1かたまりを切り分ける。形は src-tauri/src/player.rs の pack と同じ */
export function unpack(buf: ArrayBuffer): Item[] {
  const v = new DataView(buf);
  const out: Item[] = [];
  let i = 0;
  while (i + 9 <= buf.byteLength) {
    const [side, n, size] = [v.getUint8(i), v.getInt32(i + 1, true), v.getInt32(i + 5, true)];
    i += 9;
    const len = Math.max(0, size);
    out.push({ side, n, size, body: new Uint8Array(buf, i, len) });
    i += len;
  }
  return out;
}

/** MacのWebKitで音を出せるよう、再生ボタンやキーを押した時点で音を開く。 */
export function startAudio() {
  const ctx = new AudioContext({ latencyHint: "interactive" });
  void ctx.resume();
  return ctx;
}

export class Playback {
  private readonly out = new Channel<ArrayBuffer>();
  private readonly sides = [new Map<number, Picture>(), new Map<number, Picture>()];
  private readonly last: (Promise<Picture> | null)[] = [null, null];
  private t0: number | null = null;
  private held = true;
  private readyAt: number | null = null;
  private ended = false;
  private timer = 0;
  private told = 0;
  private sounds: { n: number; buf: AudioBuffer }[] = [];
  private live = new Set<AudioBufferSourceNode>();

  constructor(
    private readonly ctx: AudioContext,
    sel: Sel,
    private readonly from: number,
    private readonly total: number,
    private readonly fps: number,
    size: [number, number],
    private readonly show: (k: number, left: Picture, right: Picture) => void,
    private readonly done: () => void,
  ) {
    this.out.onmessage = (b) => this.take(b);
    api.play(sel, from, size[0], size[1], this.out);
    this.timer = requestAnimationFrame(this.tick);
  }

  stop() {
    if (this.ended) return;
    this.ended = true;
    cancelAnimationFrame(this.timer);
    api.halt();
    // シークの前後で音の時計は共用する。前の位置の予約だけを取り消す。
    for (const s of this.live) {
      s.stop();
      s.disconnect();
    }
    this.live.clear();
    for (const m of this.sides) m.forEach((p) => p?.close());
  }

  private take(buf: ArrayBuffer) {
    if (this.ended) return;
    for (const it of unpack(buf)) {
      if (it.side === 2) {
        this.sound(it.n, it.body);
        continue;
      }
      const map = this.sides[it.side];
      if (it.size < 0) {
        this.last[it.side] = null;
        map.set(it.n, null);
        continue;
      }
      // 長さ0は「前のフレームと同じ絵」
      const p = it.size === 0 ? this.last[it.side] : createImageBitmap(new Blob([it.body.slice()], { type: "image/jpeg" })).catch(() => null);
      this.last[it.side] = p;
      void p?.then((b) => {
        if (this.ended) b?.close();
        else map.set(it.n, b);
      });
    }
  }

  private sound(n: number, body: Uint8Array) {
    const f = new Float32Array(body.slice().buffer);
    const buf = this.ctx.createBuffer(2, f.length / 2, SR);
    const [l, r] = [buf.getChannelData(0), buf.getChannelData(1)];
    for (let i = 0; i < l.length; i++) {
      l[i] = f[2 * i];
      r[i] = f[2 * i + 1];
    }
    if (this.t0 === null) this.sounds.push({ n, buf });
    else this.ring(n, buf);
  }

  private ring(n: number, buf: AudioBuffer) {
    const at = this.t0! + (n * CHUNK) / SR;
    if (at + buf.duration <= this.ctx.currentTime) return;
    const s = this.ctx.createBufferSource();
    s.buffer = buf;
    s.connect(this.ctx.destination);
    s.onended = () => this.live.delete(s);
    this.live.add(s);
    if (at >= this.ctx.currentTime) s.start(at);
    else s.start(this.ctx.currentTime, this.ctx.currentTime - at);
  }

  /** k フレーム目から先に、すぐ出せる絵が何枚あるか */
  private stock(k: number) {
    let n = 0;
    while (n < READY && k + n < this.total && this.sides.every((m) => m.has(k + n))) n++;
    return k + n >= this.total ? READY : n;
  }

  private readonly tick = (now: number) => {
    if (this.ended) return;
    this.timer = requestAnimationFrame(this.tick);
    if (this.t0 === null) {
      if (this.stock(this.from) < READY) return;
      // 音のない区間にも再生側から無音が届く。読み出し自体が止まった場合だけ映像を先に出す。
      this.readyAt ??= now;
      if (this.sounds.length === 0 && now - this.readyAt < 2000) return;
      this.t0 = this.ctx.currentTime + 0.06;
      this.held = false;
      for (const s of this.sounds) this.ring(s.n, s.buf);
      this.sounds = [];
      void this.ctx.resume();
    }
    // 耳に届くまでの遅れを引いて、絵と音をそろえる
    const lag = this.ctx.outputLatency || 0;
    const k = this.from + Math.max(0, Math.floor((this.ctx.currentTime - lag - this.t0) * this.fps));
    if (k >= this.total) {
      this.stop();
      this.done();
      return;
    }
    // 絵が間に合わないときは、音も止めて待つ。ずれたまま進めない
    const n = this.stock(k);
    if (!this.held && n === 0) {
      this.held = true;
      void this.ctx.suspend();
    } else if (this.held && n >= READY) {
      this.held = false;
      void this.ctx.resume();
    }
    if (k - this.told >= 6 || k < this.told) {
      this.told = k;
      api.playing(k);
    }
    if (n === 0) return;
    this.show(k, this.sides[0].get(k) ?? null, this.sides[1].get(k) ?? null);
    for (const m of this.sides) {
      const now = m.get(k);
      for (const [i, p] of m) {
        if (i >= k) break;
        m.delete(i);
        if (p && p !== now && m.get(i + 1) !== p) p.close();
      }
    }
  };
}
