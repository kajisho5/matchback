// 画面に出す言葉。どこからでも t.… で使う。言葉が替わったら、画面は描き直される（api.ts の useLang）。
import { en } from "./en";
import { ja, type Words } from "./ja";

export type Lang = "ja" | "en";
/** Rustから届く文。両方の言葉が入っている */
export type Text = { ja: string; en: string };

export let lang: Lang = "ja";
export let t: Words = ja;

export function speak(to: Lang) {
  [lang, t] = to === "ja" ? ["ja", ja] : ["en", en];
}

export const said = (s: Text) => s[lang];
