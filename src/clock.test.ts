import { describe, expect, it } from "vitest";
import { Clock, typed } from "./clock";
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
    const late = df.frame("23:59:00;00")!;
    expect(typed(df, late, "23:59:10;00")).toBe(600);
    expect(typed(df, late, "00:00:00;00")).toBe(df.day - late);
    expect(typed(df, late, "あ")).toBeNull();
  });

  it("長さを言葉にする", () => {
    expect([8.4, 95, 3725].map(ja.duration)).toEqual(["8.4秒", "1分35秒", "1時間2分"]);
    expect([8.4, 95, 3725].map(en.duration)).toEqual(["8.4 s", "1 min 35 s", "1 h 2 min"]);
  });
});
