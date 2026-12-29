// タイムコードとフレーム数を行き来する時計。engine/src/timecode.rs と同じ計算。
export type Rate = { num: number; den: number };

export const fpsOf = (r: Rate) => r.num / r.den;

/** 表示用のフレームレート。59.94 や 25 */
export const rateLabel = (r: Rate) => (r.den === 1 ? `${r.num}` : (r.num / r.den).toFixed(2));

export class Clock {
  readonly base: number;
  private readonly skip: number;
  readonly drop: boolean;

  constructor(
    readonly rate: Rate,
    drop: boolean,
  ) {
    this.base = Math.floor((rate.num + Math.floor(rate.den / 2)) / rate.den);
    this.drop = drop && rate.den !== 1 && this.base % 30 === 0;
    this.skip = this.drop ? this.base / 15 : 0;
  }

  get day() {
    return this.base * 86400 - this.skip * (1440 - 144);
  }

  tc(frame: number): string {
    let n = ((frame % this.day) + this.day) % this.day;
    if (this.drop) {
      const ten = this.base * 600 - this.skip * 9;
      const one = this.base * 60 - this.skip;
      const [d, r] = [Math.floor(n / ten), n % ten];
      n += this.skip * 9 * d + (r >= this.skip ? this.skip * Math.floor((r - this.skip) / one) : 0);
    }
    const s = Math.floor(n / this.base);
    const two = (x: number) => String(x).padStart(2, "0");
    return `${two(Math.floor(s / 3600) % 24)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}${this.drop ? ";" : ":"}${two(n % this.base)}`;
  }

  /** 書かれた時刻をフレーム数にする。「140401;43」のような区切りの無い書き方も読む */
  frame(text: string): number | null {
    const raw = text.trim().normalize("NFKC");
    const parts = /^\d{7,8}$/.test(raw) ? raw.padStart(8, "0").match(/../g)! : raw.split(/[:;.,\s]+/);
    if (parts.length !== 4 || parts.some((p) => !/^\d{1,2}$/.test(p))) return null;
    const [h, m, s, f] = parts.map(Number);
    if (h > 23 || m > 59 || s > 59 || f >= this.base) return null;
    if (s === 0 && m % 10 !== 0 && f < this.skip) return null;
    const t = h * 60 + m;
    return (t * 60 + s) * this.base + f - this.skip * (t - Math.floor(t / 10));
  }
}

/** 符号付きの整数だけを受け付ける。小数や時刻の途中までをフレーム数にしない */
export function offset(text: string): number | null {
  const raw = text.normalize("NFKC").trim().replace("−", "-");
  const value = Number(raw);
  return /^[+-]?\d+$/.test(raw) && Number.isSafeInteger(value) ? value : null;
}

/** 打ち込まれた時刻が、本番の頭（origin）から何フレーム目か。日付をまたぐ収録では、近いほうの日と読む */
export function typed(clock: Clock, origin: number, text: string): number | null {
  const n = clock.frame(text);
  const half = clock.day / 2;
  return n === null ? null : ((((n - origin + half) % clock.day) + clock.day) % clock.day) - half;
}
