// 画面に出す言葉。どこからでも t.… で使う。言葉が替わったら、画面は描き直される（api.ts の useLang）。
import { en } from "./en";
import { ja, type Words } from "./ja";
import { onlyPgm } from "./pgm";

export type Lang = "ja" | "en";
/** Rustから届く文。両方の言葉が入っている */
export type Text = { ja: string; en: string };

export let lang: Lang = "ja";
export let t: Words = ja;

const base = { ja, en };
const pgm = { ja: onlyPgm(ja, "ja"), en: onlyPgm(en, "en") };
/** ISO収録が無く、PGM収録だけで作業している */
let bare = false;

export function speak(to: Lang, onlyPgm = bare) {
  [lang, bare] = [to, onlyPgm];
  t = (bare ? pgm : base)[lang];
}

export const said = (s: Text) => s[lang];
