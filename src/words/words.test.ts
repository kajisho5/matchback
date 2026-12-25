import { describe, expect, it } from "vitest";
import { en } from "./en";
import { ja } from "./ja";

/** 言葉を全部取り出す。数や名前を埋め込む物は、いろいろな値を渡して作らせる */
function all(x: unknown, at = ""): [string, string][] {
  if (typeof x === "string") return [[at, x]];
  if (typeof x === "function") {
    const tries: unknown[][] = [[0, 0, 0], [1, 1, 1], [2, 1, 3], [-2, 0, 0], [100, 2], [4000], ["X", 1, 3], ["X", "Y"], ["", ""], [["X", "Y"]], [[0, 0]], [[1, 2]], [true]];
    return tries.flatMap((a) => {
      try {
        const s = x(...a);
        return typeof s === "string" ? [[at, s] as [string, string]] : [];
      } catch {
        return [];
      }
    });
  }
  return Object.entries(x as object).flatMap(([k, v]) => all(v, `${at}.${k}`));
}

describe("画面の言葉", () => {
  it("英語の画面に、日本語が混ざらない", () => {
    expect(all(en).filter(([, s]) => /[ぁ-んァ-ヶ一-龠、。「」（）]/.test(s))).toEqual([]);
  });

  it("業界の言葉にそろえる。前に使っていた、通じない言い方に戻さない", () => {
    const old = /コマ|本線|\dカメ(?!ラ)|合い具合|段に|版|切り替えの記録|収録のまま(?<!(?:ISO|PGM)収録のまま)/;
    expect(all(ja).filter(([, s]) => old.test(s))).toEqual([]);
  });

  it("空の言葉が無い", () => {
    for (const w of [ja, en]) expect(all(w).filter(([at, s]) => !s && !/\.(gap|slips|cameras)$/.test(at))).toEqual([]);
  });

  it("ヘルプの項目は、どちらの言葉でも同じ並び", () => {
    const shape = (w: typeof ja) => w.help.sections.map((s) => [s.id, s.blocks.map((b) => Object.keys(b)[0])]);
    expect(shape(en)).toEqual(shape(ja));
  });
});
