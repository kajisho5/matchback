/** ページの文。日本語と英語で同じ形を持つ */
export type Lang = "ja" | "en";
export interface Words {
  title: string;
  description: string;
  /** 折り返してよい区切りごとに分ける。内側の配列が1つの文 */
  headline: string[][];
  lead: string;
  iso: string;
  original: string;
  compare: string;
  mac: string;
  windows: string;
  systems: string;
  pick: string;
  steps: { title: string; text: string; alt: string }[];
  questions: { q: string; a: string; link?: { text: string; href: string } }[];
  report: string;
  other: string;
  notice: string;
  missing: { title: string; back: string };
}
export const REPO = "https://github.com/kajisho5/matchback";
export { ja } from "./ja";
export { en } from "./en";
