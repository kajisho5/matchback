// アプリの中身の代わり。画面だけをブラウザで動かすために、Tauriの受け口へ架空の本番を返す。
(() => {
  const CUTS = [[312, 1], [286, 3], [307, 2], [450, 1], [435, 4], [414, 3], [229, 2], [438, 4], [436, 1], [252, 2], [257, 3], [304, 1], [257, 4], [325, 2], [358, 1], [340, 3], [360, 4], [255, 2], [405, 4], [468, 1], [232, 2], [335, 3], [322, 2], [353, 4], [381, 1], [279, 3], [210, 2]];
  const cuts = [];
  let total = 0;
  for (const [n] of CUTS) (cuts.push(total), (total += n));
  const rate = { num: 60000, den: 1001 };
  const show = { generation: 1, name: "架空の公演", root: "/Volumes/SSD_A/架空の公演", ...rate, drop: true, origin: 3032976, total, width: 1920, height: 1080, cameras: [1, 2, 3, 4, 5].map((n) => ({ n, name: `Camera ${n}` })), cuts, shots: CUTS.map((c) => c[1]), notes: ["3カメの収録が1本足りません。"] };
  const info = { width: 1920, height: 1080, ...rate, seconds: 150, sound: true, uneven: false, interlaced: false, tc: null };
  const file = (id, name, camera, state, span, more = {}) => ({ id, name, path: `/Volumes/SSD_A/カメラ素材/${name}`, camera, state, note: "", used: true, info, span, shift: 0, points: 14, worst: 0.4, drift: -1.7, slips: [1, 0], overlap: 0, ...more });
  const files = [
    file(1, "A001_0821.MOV", 1, "matched", [-1180, 9600]),
    file(2, "C0001.MP4", 2, "matched", [-1500, 2000]),
    file(3, "C0002.MP4", 2, "matched", [2500, 5100]),
    file(4, "P1000417.MOV", 3, "matched", [-400, 9600], { shift: 3 }),
    file(5, "DSC_4410.MP4", 4, "matched", [-700, 9400], { info: { ...info, sound: false } }),
  ];
  const undecided = file(6, "C0003.MP4", 2, "undecided", [5300, 8000], { note: "動きが少なく、絵で確かめられませんでした。", points: 0, drift: null });
  const broken = [file(7, "GOPR0007.MP4", null, "failed", null, { info: null, note: "映像が入っていません。" }), file(8, "C0009.MP4", null, "gone", null, { info: null })];
  const open = { state: "open", version: "21", project: "冬の公演 編集", fps: "59.94", rendering: false };
  const base = { rev: 1, opening: false, held: 0, show, files, lanes: 1, job: null, paused: false, ready: true, davinci: open, sending: null, sent: null, changed: false, trouble: null, update: { version: null, part: null } };
  /** 確かめる場面 */
  const SCENES = {
    最初: { show: null, files: [] },
    預かり: { show: null, files: [], held: 6 },
    収録だけ: { files: [] },
    合わせ中: { files: files.map((f, i) => (i < 2 ? f : { ...f, camera: null, span: null, state: i === 2 ? "working" : "waiting" })), job: { file: 3, part: 0.4 } },
    未定あり: { files: [...files, undecided, ...broken.map((f) => ({ ...f, used: f.state === "failed" }))] },
    見つからない: { files: [...files, broken[1]] },
    そろった: { update: { version: "9.9.9", part: null } },
    送った: { sent: { project: "冬の公演 編集", timeline: "架空の公演 元素材" } },
    送信中: { sending: "asking", update: { version: "9.9.9", part: null } },
    開けない素材: { trouble: { kind: "send", detail: { why: "cannot_open", files: ["C0001.MP4", "P1000417.MOV"] } } },
    受け付けない: { trouble: { kind: "send", detail: { why: "refused" } } },
    書けない: { trouble: { kind: "export", detail: "この場所には書き込めませんでした。" } },
  };
  const v = { ...base, ...SCENES[new URLSearchParams(location.search).get("scene")] };
  const bars = (cam) => {
    const mine = v.files.filter((f) => f.camera === cam && f.span && f.used).map((f) => [Math.max(0, f.span[0]), Math.min(total, f.span[1]), f]);
    const out = [];
    let at = 0;
    for (const [a, b, f] of mine) {
      if (a > at) out.push({ a: at, b: a, fill: "live", file: null });
      out.push({ a, b, fill: f.state === "undecided" ? "undecided" : "original", file: f.id });
      at = b;
    }
    if (at < total) out.push({ a: at, b: total, fill: "live", file: null });
    return out;
  };
  const cameras = Object.fromEntries(show.cameras.map((c) => [c.n, bars(c.n)]));
  const air = CUTS.flatMap(([n, cam], i) => cameras[cam].filter((b) => b.b > cuts[i] && b.a < cuts[i] + n).map((b) => ({ a: Math.max(b.a, cuts[i]), b: Math.min(b.b, cuts[i] + n), fill: b.fill, file: null })));
  const shot = (key, frame, name, live) => ({ key, frame, name, time: "00:00:15;03", live });
  const pair = ({ sel, k }) => {
    const cam = sel.kind === "camera" ? sel.n : show.shots[cuts.findLastIndex((c) => c <= k)];
    const f = sel.kind === "file" ? v.files.find((x) => x.id === sel.id) : v.files.find((x) => x.camera === cam && x.state === "matched" && x.span[0] <= k && k < x.span[1]);
    const there = f && f.span && f.span[0] <= k && k < f.span[1];
    const left = shot(sel.kind === "air" ? "p0" : `i${cam}-0`, k, "収録", true);
    return { left, right: there ? shot(`f${f.id}`, k, f.name, false) : sel.kind === "file" ? null : shot(`i${cam}-0`, k, "収録", true) };
  };
  const wave = new Uint8Array(Math.ceil((total * rate.den) / rate.num) * 50).map((_, i) => 60 + 50 * Math.abs(Math.sin(i / 30)));
  const back = new Map();
  let n = 0;
  /** 画面から頼まれたこと */
  window.__asked = [];
  const answer = { view: () => v, lanes: () => ({ rev: 1, cameras, air }), wave: () => wave.buffer, pair };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    convertFileSrc: () => "/pic/",
    transformCallback: (f) => (back.set(++n, f), n),
    unregisterCallback: (id) => back.delete(id),
    invoke: async (name, args) => {
      if (answer[name]) return answer[name](args);
      if (!/^plugin:event|^plugin:window|^look$|^writable$/.test(name)) window.__asked.push(`${name} ${JSON.stringify(args)}`);
      if (name === "plugin:dialog|save") return "/Users/編集/架空の公演 元素材.fcpxml";
      return null;
    },
  };
})();
