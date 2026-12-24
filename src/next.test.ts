import { describe, expect, it } from "vitest";
import type { File, View } from "./api";
import { next, ready } from "./next";

const show = { generation: 1, name: "架空公演", root: "/a", num: 60000, den: 1001, drop: true, origin: 0, total: 9000, width: 1920, height: 1080, cameras: [{ n: 1, name: "Camera 1" }], cuts: [0], shots: [1], notes: [] };
const file = (id: number, state: File["state"], more: Partial<File> = {}): File => ({ id, name: `C${id}.MP4`, path: `/b/C${id}.MP4`, camera: 1, state, note: "", used: true, info: null, span: [0, 100], shift: 0, points: 5, worst: 0.2, drift: null, slips: [0, 0], overlap: 0, ...more });
const view = (more: Partial<View> = {}): View => ({ rev: 1, opening: false, held: 0, show, files: [], lanes: 1, job: null, paused: false, ready: true, davinci: { state: "closed" }, sending: null, sent: null, changed: false, trouble: null, update: { version: null, part: null }, ...more });
const go = (n: ReturnType<typeof next>) => [...n.buttons, ...n.far].filter((b) => b.go).map((b) => b.label);

describe("次は", () => {
  it("黄色いボタンは、いつも1つまで", () => {
    const files = [[], [file(1, "waiting")], [file(1, "matched")], [file(1, "undecided")], [file(1, "undecided", { camera: null })], [file(1, "gone")], [file(1, "failed")], [file(1, "matched"), file(2, "undecided")]];
    const davinci = [null, { state: "missing" }, { state: "closed" }, { state: "silent" }, { state: "open", version: "21", project: "X", fps: "24", rendering: false }, { state: "open", version: "21", project: null, fps: "24", rendering: false }] as View["davinci"][];
    for (const f of files) for (const d of davinci) for (const to of ["open", "new"] as const) for (const paused of [false, true]) expect(go(next(view({ files: f, davinci: d, paused }), to, null)).length).toBeLessThanOrEqual(1);
  });

  it("何も無いときは、スイッチャーの収録から", () => {
    const n = next(view({ show: null }), "open", null);
    expect(n.text).toContain("スイッチャーの収録フォルダ");
    expect(go(n)).toEqual(["フォルダを選ぶ…"]);
  });

  it("何本目かを数える", () => {
    const n = next(view({ files: [file(1, "matched"), file(2, "working"), file(3, "waiting"), file(4, "failed")], job: { file: 2, part: 0.5 } }), "open", null);
    expect(n.text).toBe("C2.MP4を合わせています。3本のうち2本目です。");
    expect(n.far[0].why).toBe("全部合わせ終わると送れます");
    expect(ready(n)).toBe(false);
  });

  it("決められない素材が残っていたら、送る前に決めてもらう", () => {
    const files = [file(1, "matched"), file(2, "undecided", { note: "動きが少なく、絵で確かめられませんでした。" }), file(3, "undecided")];
    const n = next(view({ files }), "open", null);
    expect(n.file).toBe(2);
    expect(go(n)).toEqual(["この位置で決める"]);
    expect(n.far.map((b) => b.act)).toEqual(["send-anyway"]);
    expect(next(view({ files }), "open", 3).file).toBe(3);
  });

  it("使わないことにした素材は、もう聞かない", () => {
    expect(next(view({ files: [file(1, "matched"), file(2, "undecided", { used: false })] }), "open", null).buttons[0].act).toBe("send");
  });

  it("DaVinciで開いているプロジェクトの名前を出す", () => {
    const d = { state: "open", version: "21", project: "冬の公演 編集", fps: "59.94", rendering: false } as const;
    const n = next(view({ files: [file(1, "matched")], davinci: d }), "open", null);
    expect(n.text).toBe("DaVinciで開いている「冬の公演 編集」に、このタイムラインを足します。");
    expect(n.buttons.map((b) => b.act)).toEqual(["send", "to-new"]);
    expect(ready(n)).toBe(true);
    expect(next(view({ files: [file(1, "matched")], davinci: d }), "new", null).buttons.map((b) => b.act)).toEqual(["send", "to-open"]);
  });

  it("送ったあとで動かしたら、また送れるようにする", () => {
    const v = view({ files: [file(1, "matched")], sent: { project: "X", timeline: "Y 元素材" } });
    expect(next(v, "open", null).mark).toBe("できました");
    expect(go(next({ ...v, changed: true }, "open", null))).toEqual(["DaVinciに送る"]);
  });
});
