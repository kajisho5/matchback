// ISO収録が無く、PGM収録だけで作業しているときに差し替える言葉。ここに無い言葉は、ja.ts と en.ts のまま。
import type { Words } from "./ja";

type Some<T> = { [K in keyof T]?: T[K] extends (...a: never[]) => unknown ? T[K] : T[K] extends object ? Some<T[K]> : T[K] };

const ja: Some<Words> = {
  iso: "PGM収録",
  monitor: { label: (wipe) => (wipe ? "左がPGM収録、右が元素材" : "差し替え後の映像"), still: "PGM" },
  timeline: { still: "PGMのまま" },
  status: { fill: { live: "PGMのまま" } },
  props: {
    revealShow: "PGM収録の場所を開く",
    same: "PGM収録と同じ",
    useHint: "オフにすると、この素材を使わずに、カットを検出し直します。",
    cuts: "検出したカット",
  },
  dialog: {
    show: "PGM収録を読み込めませんでした",
    cannotOpenBody: "「この素材を使用」をオフにすると、その区間はPGMのままで送れます。",
    anyway: "確認していない素材は使わず、その区間はPGMのままになります",
  },
};

const en: Some<Words> = {
  iso: "PGM recording",
  monitor: { label: (wipe) => (wipe ? "PGM recording on the left, original on the right" : "Picture after replacement"), still: "PGM" },
  timeline: { still: "On PGM" },
  status: { fill: { live: "On PGM" } },
  props: {
    revealShow: "Show the PGM recording",
    same: "same as the PGM recording",
    useHint: "When off, cuts are detected again without this clip.",
    cuts: "Cuts found",
  },
  dialog: {
    show: "The PGM recording can't be read",
    cannotOpenBody: "Turn off “Use this clip” to send with the PGM recording in that part.",
    anyway: "Clips that were not checked are left out, and those parts stay on PGM",
  },
};

function mix<T extends object>(base: T, over: Some<T>): T {
  const out = { ...base };
  for (const k of Object.keys(over) as (keyof T)[]) {
    const [a, b] = [base[k], over[k]];
    out[k] = (a && b && typeof a === "object" && typeof b === "object" ? mix(a, b as Some<typeof a>) : b) as T[keyof T];
  }
  return out;
}

export const onlyPgm = (words: Words, lang: "ja" | "en"): Words => mix(words, lang === "ja" ? ja : en);
