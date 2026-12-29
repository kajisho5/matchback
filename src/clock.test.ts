import { describe, expect, it } from "vitest";
import { Clock, offset, typed } from "./clock";
import { en } from "./words/en";
import { ja } from "./words/ja";

const df = new Clock({ num: 60000, den: 1001 }, true);

describe("タイムコード", () => {
  it("行って戻っても同じ", () => {
    for (const c of [df, new Clock({ num: 30000, den: 1001 }, true), new Clock({ num: 25, den: 1 }, false), new Clock({ num: 24000, den: 1001 }, true)]) for (let i = 0; i < c.day; i += 7919) expect(c.frame(c.tc(i))).toBe(i);
  });

  it("ドロップフレームは、10分ごと以外の分の頭で番号を飛ばす", () => {
    expect(df.tc(3600)).toBe("00:01:00;04");
    expect(df.tc(35964)).toBe("00:10:00;00");
    expect(df.frame("14:03:20;12")).toBe(3032976);
  });

  it("欠番を直前の分のフレームとして受け付けない", () => {
    expect(df.frame("14:04:00;00")).toBeNull();
    expect(df.frame("14:04:00;03")).toBeNull();
    expect(df.frame("14:04:00;04")).toBe(df.frame("14:03:59;59")! + 1);
    expect(df.frame("14:10:00;00")).not.toBeNull();
    const c = new Clock({ num: 30000, den: 1001 }, true);
    expect(c.frame("14:04:00;01")).toBeNull();
    expect(c.frame("14:04:00;02")).not.toBeNull();
  });

  it("オフセットは整数だけを読む", () => {
    for (const s of ["1.5", "10:00", "-3x", "1e3", "", "9007199254740992"]) expect(offset(s)).toBeNull();
    expect(offset(" －１２３ ")).toBe(-123);
    expect(offset("+45")).toBe(45);
  });

  it("24fpsには、ドロップフレームが無い", () => {
    expect(new Clock({ num: 24000, den: 1001 }, true).tc(24)).toBe("00:00:01:00");
  });

  it("手で書かれた時刻を読む", () => {
    expect(df.frame("14032012")).toBe(3032976);
    expect(df.frame("１４：０３：２０；１２")).toBe(3032976);
    expect(df.frame("14:03")).toBeNull();
    expect(df.frame("14:03:20;60")).toBeNull();
    expect(df.frame("あ")).toBeNull();
  });

  it("日付をまたぐ収録では、近いほうの日と読む", () => {
    const late = df.frame("23:59:01;00")!;
    expect(typed(df, late, "23:59:11;00")).toBe(600);
    expect(typed(df, late, "00:00:00;00")).toBe(df.day - late);
    expect(typed(df, late, "あ")).toBeNull();
  });

  it("長さを言葉にする", () => {
    expect([8.4, 95, 3725].map(ja.duration)).toEqual(["8.4秒", "1分35秒", "1時間2分"]);
    expect([8.4, 95, 3725].map(en.duration)).toEqual(["8.4 s", "1 min 35 s", "1 h 2 min"]);
  });
});
