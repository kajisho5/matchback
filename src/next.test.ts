import { afterEach, describe, expect, it } from "vitest";
import type { File, View } from "./api";
import { blocked, next } from "./next";
import { speak, t } from "./words";

const show = { generation: 1, name: "架空公演", root: "/a", num: 60000, den: 1001, drop: true, bare: false, origin: 0, total: 9000, width: 1920, height: 1080, cameras: [{ n: 1, name: "Camera 1" }], cuts: [0], shots: [1], sound: true, audio_cameras: 1, wav_cameras: 0, iso_cameras: 0, notes: [] };
const file = (id: number, state: File["state"], more: Partial<File> = {}): File => ({ id, name: `C${id}.MP4`, path: `/b/C${id}.MP4`, camera: 1, state, note: { ja: "", en: "" }, used: true, info: null, span: [0, 100], shift: 0, points: 5, worst: 0.2, drift: null, slips: [0, 0], overlap: 0, ...more });
const view = (more: Partial<View> = {}): View => ({ rev: 1, opening: false, held: 0, ask: false, show, files: [], lanes: 1, job: null, paused: false, ready: true, cutting: false, davinci: { state: "closed" }, sending: null, sent: null, changed: false, trouble: null, update: { checking: false, installing: false, version: null, part: null }, project: null, undo: false, redo: false, ...more });
const go = (n: ReturnType<typeof next>) => [...n.buttons, ...n.far].filter((b) => b.go).map((b) => b.label);

describe("次は", () => {
  afterEach(() => speak("ja"));

  it("黄色いボタンは、いつも1つまで", () => {
    const files = [[], [file(1, "waiting")], [file(1, "matched")], [file(1, "undecided")], [file(1, "undecided", { camera: null })], [file(1, "gone")], [file(1, "failed")], [file(1, "matched"), file(2, "undecided")]];
    const davinci = [null, { state: "missing" }, { state: "closed" }, { state: "silent" }, { state: "open", version: "21", project: "X", fps: "24", rendering: false }, { state: "open", version: "21", project: null, fps: "24", rendering: false }] as View["davinci"][];
    for (const f of files) for (const d of davinci) for (const to of ["open", "new"] as const) for (const paused of [false, true]) expect(go(next(view({ files: f, davinci: d, paused }), to, null)).length).toBeLessThanOrEqual(1);
  });

  it("何も無いときは、スイッチャーの収録から", () => {
    const n = next(view({ show: null }), "open", null);
    expect(n.text).toBe("スイッチャーの収録を読み込みます。");
    expect(go(n)).toEqual(["フォルダを選択…"]);
    expect(n.buttons.map((b) => b.act)).toEqual(["pick", "pick-pgm"]);
    speak("en");
    expect(next(view({ show: null, held: 1 }), "open", null).text).toBe("Add the switcher recording. 1 original clip waiting.");
  });

  it("カットを見つけ終わるまで、送れない", () => {
    const v = view({ files: [file(1, "matched"), file(2, "undecided")], cutting: true, job: { file: null, part: 0.4 } });
    const n = next(v, "open", null);
    expect([n.mark, n.part, blocked(n)]).toEqual(["working", 0.4, "カットの検出が終わると送れます"]);
    expect(go(next({ ...v, paused: true, job: null }, "open", null))).toEqual(["再開"]);
    // 見つけ終わったら、要確認の素材を聞く
    expect(next({ ...v, cutting: false, job: null }, "open", null).file).toBe(2);
  });

  it("PGM収録だけのときは、「ISO収録」と言わない", () => {
    speak("ja", true);
    expect([t.iso, t.status.fill.live, t.timeline.still, t.props.same]).toEqual(["PGM収録", "PGMのまま", "PGMのまま", "PGM収録と同じ"]);
    speak("en");
    expect(t.status.fill.live).toBe("On PGM");
    speak("ja", false);
    expect(t.status.fill.live).toBe("ISO収録のまま");
  });

  it("PGMも元素材もないときに収録の音声とISO映像を渡せる", () => {
    for (const [wav_cameras, iso_cameras] of [[4, 0], [0, 4], [4, 4]]) {
      const v = view({ show: { ...show, sound: false, audio_cameras: 0, wav_cameras, iso_cameras } });
      const line = next(v, "open", null);
      expect(blocked(line)).toBeUndefined();
      expect(line.far.map((b) => b.act)).toEqual(["send", "premiere"]);
      expect(blocked(next({ ...v, show: { ...v.show!, bare: true } }, "open", null))).toBeDefined();
    }
  });

  it("DaVinciの素材確認だけ本数と進捗を表示する", () => {
    const n = next(view({ sending: { checking: { done: 2, total: 8 } } }), "open", null);
    expect(n.part).toBe(0.25);
    expect(n.text).toContain("2／8");
    expect(next(view({ sending: "loading" }), "open", null).part).toBeNull();
  });

  it("何本目かを数える", () => {
    const v = view({ files: [file(1, "matched"), file(2, "working"), file(3, "waiting"), file(4, "failed")], job: { file: 2, part: 0.5 } });
    const n = next(v, "open", null);
    expect(n.text).toBe("C2.MP4を同期しています（2／3本）。");
    expect(n.far[0].why).toBe("同期が終わると送れます");
    expect(blocked(n)).toBe("同期が終わると送れます");
    speak("en");
    expect(next(v, "open", null).text).toBe("Syncing C2.MP4 (2 of 3).");
  });

  it("要確認の素材が残っていたら、送る前に確かめてもらう", () => {
    const files = [file(1, "matched"), file(2, "undecided", { note: { ja: "映像が一致する位置が見つかりませんでした。", en: "No position with matching picture was found." } }), file(3, "undecided")];
    const n = next(view({ files }), "open", null);
    expect(n.file).toBe(2);
    expect(n.text).toBe("C2.MP4の位置を確認してください。映像が一致する位置が見つかりませんでした。");
    expect(go(n)).toEqual(["この位置で確定"]);
    expect(n.far.map((b) => b.act)).toEqual(["send-anyway"]);
    expect(next(view({ files }), "open", 3).file).toBe(3);
  });

  it("使わないことにした素材は、もう聞かない", () => {
    expect(next(view({ files: [file(1, "matched"), file(2, "undecided", { used: false })] }), "open", null).buttons[0].act).toBe("send");
  });

  it("残りが全部オフラインなら、再リンクを勧める", () => {
    const n = next(view({ files: [file(1, "gone")] }), "open", null);
    expect(n.buttons[0].act).toBe("relocate");
    expect(blocked(n)).toBe("元素材の同期が終わると使えます");
  });

  it("DaVinciで開いているプロジェクトの名前を出す", () => {
    const d = { state: "open", version: "21", project: "冬の公演 編集", fps: "59.94", rendering: false } as const;
    const n = next(view({ files: [file(1, "matched")], davinci: d }), "open", null);
    expect(n.text).toBe("DaVinciで開いている「冬の公演 編集」に、タイムラインを追加します。");
    expect(n.buttons.map((b) => b.act)).toEqual(["send", "to-new"]);
    expect(blocked(n)).toBeUndefined();
    expect(next(view({ files: [file(1, "matched")], davinci: d }), "new", null).buttons.map((b) => b.act)).toEqual(["send", "to-open"]);
  });

  it("送ったあとで動かしたら、また送れるようにする", () => {
    const v = view({ files: [file(1, "matched")], sent: { project: "X", timeline: "Y 元素材" } });
    expect(next(v, "open", null).mark).toBe("done");
    expect(go(next({ ...v, changed: true }, "open", null))).toEqual(["DaVinciに送る"]);
  });
});
