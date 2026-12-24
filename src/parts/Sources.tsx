import type { File, Lanes, Sel, View } from "../api";
import { api, thumbUrl } from "../api";
import { Clock, length, rateLabel } from "../clock";
import { Icon, IconButton, type IconName } from "../icons";

const sign: Partial<Record<File["state"], IconName>> = { undecided: "warn", failed: "warn", gone: "warn" };

/** 素材の一覧の「始まり」の欄 */
function when(f: File, clock: Clock, origin: number): { text: string; warn?: boolean } {
  if (!f.used) return { text: "使わない" };
  switch (f.state) {
    case "reading":
      return { text: "確認中" };
    case "waiting":
      return { text: "待ち" };
    case "working":
      return { text: "合わせ中" };
    case "undecided":
      return { text: "未定", warn: true };
    case "failed":
      return { text: "開けない", warn: true };
    case "gone":
      return { text: "ない", warn: true };
    default:
      return { text: f.span ? clock.tc(origin + f.span[0]).slice(0, 8) : "" };
  }
}

export function Sources({ view, lanes, sel, choose, pick }: { view: View; lanes: Lanes; sel: Sel; choose: (s: Sel) => void; pick: (folder: boolean) => void }) {
  const show = view.show!;
  const clock = new Clock(show, show.drop);
  const file = sel.kind === "file" ? view.files.find((f) => f.id === sel.id) : undefined;
  return (
    <section className="frame" aria-label="素材">
      <div className="tabs">
        <div className="tab">素材</div>
      </div>
      <Peek view={view} lanes={lanes} sel={sel} file={file} />
      <div className="row border-b border-line text-[12px] text-sub">
        <span />
        <span>名前</span>
        <span>カメラ</span>
        <span>始まり</span>
        <span />
      </div>
      <div className="scroll min-h-0 flex-1" role="listbox" aria-label="入れた素材">
        <button type="button" role="option" aria-selected={sel.kind === "air"} className={`row pick ${sel.kind === "air" ? "chosen" : ""}`} onClick={() => choose({ kind: "air" })}>
          <span className="text-sub">
            <Icon n="switcher" />
          </span>
          <span>スイッチャーの収録</span>
          <span>{show.cameras.length}台</span>
          <span>{clock.tc(show.origin).slice(0, 8)}</span>
          <span />
        </button>
        {view.files.map((f) => {
          const w = when(f, clock, show.origin);
          const on = sel.kind === "file" && sel.id === f.id;
          const ok = f.used && (f.state === "matched" || f.state === "hand");
          const tone = w.warn ? "text-warn" : ok ? "text-original" : f.state === "working" ? "text-text" : "text-sub";
          const mark = f.used ? sign[f.state] : undefined;
          return (
            <button key={f.id} type="button" role="option" aria-selected={on} title={f.note ? `${f.name}\n${f.note}` : f.path} className={`row pick ${on ? "chosen" : ""} ${ok || w.warn || f.state === "working" ? "" : "text-sub"}`} onClick={() => choose({ kind: "file", id: f.id })}>
              <span className={tone}>
                <Icon n="video" />
              </span>
              <span>{f.name}</span>
              <span>{f.camera ?? ""}</span>
              <span className={w.warn ? "text-warn" : ""}>{w.text}</span>
              <span className="text-warn">{mark && <Icon n={mark} />}</span>
            </button>
          );
        })}
        {view.files.length === 0 && (
          <div className="px-5 py-6 text-center">
            <p className="font-semibold">カメラの元素材をここにドロップ</p>
            <p className="hint mt-1">全カメラぶんをまとめて入れられます。名前はそのままで大丈夫です。</p>
          </div>
        )}
      </div>
      <div className="flex h-8 flex-none items-center gap-1 border-t border-line px-1.5">
        <IconButton n="add" s={16} label="動画を足す…" onClick={() => pick(false)} />
        <IconButton n="folder" s={16} label="フォルダを足す…" onClick={() => pick(true)} />
        <span className="flex-1" />
        <IconButton n="trash" s={16} label="一覧から外す（ファイルは消えません）" className="text-sub" disabled={!file} onClick={() => file && api.remove(file.id)} />
      </div>
    </section>
  );
}

/** 選んでいる物の、小さい絵と素性 */
function Peek({ view, lanes, sel, file }: { view: View; lanes: Lanes; sel: Sel; file?: File }) {
  const show = view.show!;
  let [cam, at] = [0, Math.floor(show.total / 2)];
  let lines = ["スイッチャーの収録", `カメラ${show.cameras.length}台、${show.width}×${show.height} ${rateLabel(show)}`, length((show.total * show.den) / show.num)];
  if (file) {
    const i = file.info;
    lines = [file.name, [file.camera !== null && `${file.camera}カメ`, i && `${i.width}×${i.height} ${rateLabel(i)}${i.interlaced ? "i" : "p"}`].filter(Boolean).join("、"), i ? length(i.seconds) : ""];
    if (file.camera !== null && file.span) [cam, at] = [file.camera, Math.floor((Math.max(0, file.span[0]) + Math.min(show.total, file.span[1])) / 2)];
    else cam = -1;
  } else if (sel.kind === "camera") {
    cam = sel.n;
    const mine = lanes.cameras[sel.n]?.filter((b) => b.fill === "original") ?? [];
    lines = [`${sel.n}カメ`, show.cameras.find((c) => c.n === sel.n)?.name ?? "", mine.length ? "" : "元素材が入っていません"];
  }
  return (
    <div className="flex h-20 flex-none gap-3 border-b border-line p-2">
      <span className="block h-[63px] w-28 flex-none bg-black">{cam >= 0 && at >= 0 && at < show.total && <img key={`${cam}-${at}`} src={thumbUrl(cam, at, 126, false)} alt="" className="block h-[63px] w-28" />}</span>
      <div className="min-w-0 leading-[18px]">
        <b className="block truncate font-semibold" title={lines[0]}>
          {lines[0]}
        </b>
        <span className="block truncate">{lines[1]}</span>
        <span className="block truncate">{lines[2]}</span>
      </div>
    </div>
  );
}
