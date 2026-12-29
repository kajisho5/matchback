// アプリの中身の代わり。画面だけをブラウザで動かすために、Tauriの受け口へ架空の本番を返す。
(() => {
  const CUTS = [[312, 1], [286, 3], [307, 2], [450, 1], [435, 4], [414, 3], [229, 2], [438, 4], [436, 1], [252, 2], [257, 3], [304, 1], [257, 4], [325, 2], [358, 1], [340, 3], [360, 4], [255, 2], [405, 4], [468, 1], [232, 2], [335, 3], [322, 2], [353, 4], [381, 1], [279, 3], [210, 2]];
  const cuts = [];
  let total = 0;
  for (const [n] of CUTS) (cuts.push(total), (total += n));
  const rate = { num: 60000, den: 1001 };
  const show = { generation: 1, name: "架空の公演", root: "/Volumes/SSD_A/架空の公演", ...rate, drop: true, bare: false, origin: 3032976, total, width: 1920, height: 1080, cameras: [1, 2, 3, 4, 5].map((n) => ({ n, name: `Camera ${n}` })), cuts, shots: CUTS.map((c) => c[1]), sound: true, audio_cameras: 3, wav_cameras: 0, iso_cameras: 0, notes: [{ ja: "ISO収録に、読み込めないファイルがあります：架空の公演 CAM 3 02.mp4", en: "Some files of the ISO recording can't be read: 架空の公演 CAM 3 02.mp4" }] };
  const info = { width: 1920, height: 1080, ...rate, seconds: 150, sound: true, uneven: false, interlaced: false, tc: null };
  const file = (id, name, camera, state, span, more = {}) => ({ id, name, path: `/Volumes/SSD_A/カメラ素材/${name}`, camera, state, note: { ja: "", en: "" }, used: true, info, span, shift: 0, points: 14, worst: 0.4, drift: -1.7, slips: [1, 0], overlap: 0, ...more });
  const files = [
    file(1, "A001_0821.MOV", 1, "matched", [-1180, 9600]),
    file(2, "C0001.MP4", 2, "matched", [-1500, 2000]),
    file(3, "C0002.MP4", 2, "matched", [2500, 5100]),
    file(4, "P1000417.MOV", 3, "matched", [-400, 9600], { shift: 3 }),
    file(5, "DSC_4410.MP4", 4, "matched", [-700, 9400], { info: { ...info, sound: false } }),
  ];
  const undecided = file(6, "C0003.MP4", 2, "undecided", [5300, 8000], { note: { ja: "映像が一致する位置が見つかりませんでした。", en: "No position with matching picture was found." }, points: 0, drift: null });
  const broken = [file(7, "GOPR0007.MP4", null, "failed", null, { info: null, note: { ja: "映像が入っていません。", en: "There is no video in this file." } }), file(8, "C0009.MP4", null, "gone", null, { info: null })];
  const open = { state: "open", version: "21", project: "冬の公演 編集", fps: "59.94", rendering: false };
  const base = { rev: 1, opening: false, held: 0, ask: false, project: { path: "/Users/編集/冬の公演.matchback", dirty: true }, undo: true, redo: true, show, files, lanes: 1, job: null, paused: false, ready: true, cutting: false, davinci: open, sending: null, sent: null, changed: false, trouble: null, update: { checking: false, installing: false, version: null, part: null } };
  /** 確かめる場面 */
  const SCENES = {
    最初: { show: null, files: [], project: null },
    預かり: { show: null, files: [], held: 6, project: null },
    収録だけ: { files: [], project: null, undo: false, redo: false },
    同期中: { files: files.map((f, i) => (i < 2 ? f : { ...f, camera: null, span: null, state: i === 2 ? "working" : "waiting" })), job: { file: 3, part: 0.4 } },
    要確認あり: { files: [...files, undecided, ...broken.map((f) => ({ ...f, used: f.state === "failed" }))] },
    オフライン: { files: [...files, broken[1]] },
    そろった: { update: { version: "9.9.9", part: null } },
    ISO音声: { show: { ...show, wav_cameras: 4, iso_cameras: 4 } },
    ISO収録のみ: { files: [], show: { ...show, sound: false, audio_cameras: 0, wav_cameras: 4, iso_cameras: 4 } },
    WAVのみ: { files: [], show: { ...show, sound: false, audio_cameras: 0, wav_cameras: 4 } },
    ISO動画のみ: { files: [], show: { ...show, sound: false, audio_cameras: 0, iso_cameras: 4 } },
    PGM音声なし: { show: { ...show, sound: false } },
    元素材音声なし: { show: { ...show, audio_cameras: 0 } },
    音声なし: { show: { ...show, sound: false, audio_cameras: 0 } },
    ファイル出力: { show: { ...show, wav_cameras: 4, iso_cameras: 4 }, davinci: { state: "missing" } },
    送った: { sent: { project: "冬の公演 編集", timeline: "架空の公演 元素材" } },
    素材確認: { sending: { checking: { done: 2, total: 8 } } },
    送信中: { sending: "asking", update: { version: "9.9.9", part: null } },
    開けない素材: { trouble: { kind: "send", detail: { why: "cannot_open", files: ["C0001.MP4", "P1000417.MOV"] } } },
    受け付けない: { trouble: { kind: "send", detail: { why: "refused" } } },
    音声の確認: { trouble: { kind: "audio", detail: { ja: "タイムラインを追加しました。音声を3トラック分送りましたが、DaVinciで音声クリップを確認できたのは1トラックです。新しいタイムラインとマルチカム内の音声を確認してください。", en: "Timeline added. Audio tracks sent: 3. Tracks with clips reported by DaVinci: 1. Check the new timeline and the audio inside the multicam clip." } } },
    書けない: { trouble: { kind: "export", detail: { ja: "この場所には書き出せません。別の場所を選んでください。", en: "The file can't be written here. Choose another location." } } },
    失敗: { trouble: { kind: "send", detail: { why: "failed", project: "冬の公演 編集", detail: { ja: "応答がありませんでした。", en: "There was no response." } } } },
    動画が無い: { show: null, files: [], project: null, trouble: { kind: "empty" } },
    更新中: { update: { version: "9.9.9", checking: false, installing: true, part: 0.72 } },
    更新失敗: { trouble: { kind: "update", detail: "Connection timed out" } },
    未コピー: { trouble: { kind: "update_read_only", detail: "copy" } },
    コピー済み: { trouble: { kind: "update_read_only", detail: "open" } },
    コピー先不明: { trouble: { kind: "update_read_only", detail: "manual" } },
    最新: { trouble: { kind: "newest", detail: "0.1.0" } },
    別の物を開く: { ask: true },
    PGMだけの検出中: { cutting: true, job: { file: null, part: 0.6 }, project: null },
    PGMだけの一時停止: { cutting: true, paused: true, project: null },
    PGMだけ: {},
    カットの失敗: { trouble: { kind: "cuts", detail: { ja: "処理が途中で止まりました。", en: "The process stopped partway." } } },
  };
  const asked = new URLSearchParams(location.search);
  const v = { ...base, ...SCENES[asked.get("scene")] };
  // ISO収録が無く、PGM収録だけのとき
  const bare = asked.get("scene")?.startsWith("PGMだけ") ?? false;
  if (bare) {
    Object.assign(show, { bare, root: "/Volumes/SSD_A/PGM_REC_001.mov", cameras: show.cameras.slice(0, 4), notes: [], shots: CUTS.map((c, i) => (i === 5 || i === 16 ? null : c[1])) });
    if (v.cutting) [show.cuts, show.shots] = [cuts.slice(0, 16), show.shots.slice(0, 16)];
  }
  const recents = [
    { name: "冬の公演", root: "/Volumes/SSD_A/架空の公演", place: "/Users/編集/冬の公演.matchback", clips: 5, at: 1798000000, here: true },
    { name: "架空フォーラム 2日目", root: "/Volumes/SSD_B/架空フォーラム 2日目", place: "/Volumes/SSD_B/架空フォーラム 2日目", clips: 12, at: 1797800000, here: true },
    { name: "TESTSHOW 1201", root: "/Volumes/SSD_C/TESTSHOW 1201", place: "/Volumes/SSD_C/TESTSHOW 1201", clips: 8, at: 1796000000, here: false },
  ];
  const bars = (cam) => {
    const mine = v.files.filter((f) => f.camera === cam && f.span && f.used).map((f) => [Math.max(0, f.span[0]), Math.min(total, f.span[1]), f]);
    const out = [];
    let at = 0;
    for (const [a, b, f] of mine) {
      if (a > at && !bare) out.push({ a: at, b: a, fill: "live", file: null });
      out.push({ a, b, fill: f.state === "undecided" ? "undecided" : "original", file: f.id });
      at = b;
    }
    if (at < total && !bare) out.push({ a: at, b: total, fill: "live", file: null });
    return out;
  };
  const cameras = Object.fromEntries(show.cameras.map((c) => [c.n, bars(c.n)]));
  const air = bare ? show.cuts.map((a, i) => ({ a, b: show.cuts[i + 1] ?? (v.cutting ? cuts[16] : total), fill: show.shots[i] ? "original" : "live", file: null })) : CUTS.flatMap(([n, cam], i) => cameras[cam].filter((b) => b.b > cuts[i] && b.a < cuts[i] + n).map((b) => ({ a: Math.max(b.a, cuts[i]), b: Math.min(b.b, cuts[i] + n), fill: b.fill, file: null })));
  const shot = (key, frame, name, live) => ({ key, frame, name, time: "00:00:15;03", live });
  const pair = ({ sel, k }) => {
    const cam = sel.kind === "camera" ? sel.n : show.shots[cuts.findLastIndex((c) => c <= k)];
    const f = sel.kind === "file" ? v.files.find((x) => x.id === sel.id) : v.files.find((x) => x.camera === cam && x.state === "matched" && x.span[0] <= k && k < x.span[1]);
    const there = f && f.span && f.span[0] <= k && k < f.span[1];
    const left = shot(bare || sel.kind === "air" ? "p0" : `i${cam}-0`, k, "収録", true);
    return { left, right: there ? shot(`f${f.id}`, k, f.name, false) : sel.kind === "file" ? null : shot(bare ? "p0" : `i${cam}-0`, k, "収録", true) };
  };
  const wave = new Uint8Array(Math.ceil((total * rate.den) / rate.num) * 50).map((_, i) => 60 + 50 * Math.abs(Math.sin(i / 30)));
  const back = new Map();
  let n = 0;
  /** 画面から頼まれたこと */
  window.__asked = [];
  const answer = {
    view: () => v,
    lanes: () => ({ rev: 1, cameras, air }),
    wave: () => wave.buffer,
    pair,
    prefs: () => [{ lang: asked.get("lang") ?? "ja", check: true }, "ja-JP"],
    recents: () => (asked.has("fresh") ? [] : recents),
    cache_size: () => 48_200_000,
    version: () => "0.1.0",
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    convertFileSrc: () => "/pic/",
    transformCallback: (f) => (back.set(++n, f), n),
    unregisterCallback: (id) => back.delete(id),
    invoke: async (name, args) => {
      if (name === "write" && asked.get("scene") === "書き出し中") {
        args.channel.onmessage(0.37);
        return new Promise((resolve) => { window.finishExport = resolve; });
      }
      if (answer[name]) return answer[name](args);
      if (!/^plugin:event|^plugin:window|^look$|^menu$/.test(name)) window.__asked.push(`${name} ${JSON.stringify(args)}`);
      if (name === "plugin:dialog|save") return "/Users/編集/架空の公演 元素材.fcpxml";
      return null;
    },
  };
})();
