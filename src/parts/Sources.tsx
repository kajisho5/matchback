import { useState } from "react";
import type { File, Lanes, Sel, View } from "../api";
import { api, thumbUrl } from "../api";
import { Clock, rateLabel } from "../clock";
import { Icon, IconButton, type IconName } from "../icons";
import { clipMenu, type Commands } from "../menu";
import { said, t } from "../words";
import { useRightClick } from "./Shell";

const sign: Partial<Record<File["state"], IconName>> = { undecided: "warn", failed: "warn", gone: "warn" };

/** 素材の一覧の「開始TC」の欄。まだ決まっていなければ、いまの状態 */
function when(f: File, clock: Clock, origin: number): { text: string; warn?: boolean } {
  if (!f.used) return { text: t.media.state.unused };
  if (f.state === "matched" || f.state === "hand") return { text: f.span ? clock.tc(origin + f.span[0]).slice(0, 8) : "" };
  return { text: t.media.state[f.state], warn: f.state === "undecided" || f.state === "failed" || f.state === "gone" };
}

type By = "name" | "camera" | "start";

/** 見出しを押すたびに、小さい順、大きい順、入れた順と替わる */
function sorted(files: File[], order: { by: By; down: boolean } | null): File[] {
  if (!order) return files;
  const n = (f: File) => (order.by === "camera" ? (f.camera ?? 999) : (f.span?.[0] ?? Number.MAX_SAFE_INTEGER));
  const s = [...files].sort((a, b) => (order.by === "name" ? a.name.localeCompare(b.name, "ja", { numeric: true }) : n(a) - n(b)));
  return order.down ? s.reverse() : s;
}

type Props = {
  view: View;
  lanes: Lanes;
  sel: Sel;
  act: boolean;
  choose: (s: Sel) => void;
  /** 素材を選んで、写っている所を見せる */
  open: (id: number) => void;
  /** モニターをその場所へ移す */
  go: (k: number) => void;
  pick: (folder: boolean) => void;
  /** 右クリックのメニューに出す、いまできること */
  commands: React.RefObject<Commands>;
};

export function Sources({ view, lanes, sel, act, choose, open, go, pick, commands }: Props) {
  const w = t.media;
  const right = useRightClick();
  const show = view.show!;
  const clock = new Clock(show, show.drop);
  const file = sel.kind === "file" ? view.files.find((f) => f.id === sel.id) : undefined;
  const [order, setOrder] = useState<{ by: By; down: boolean } | null>(null);
  const head = (by: By, text: string) => (
    <button type="button" className="tap -mx-1 flex items-center gap-0.5 px-1" title={order?.by !== by ? w.sort(text) : order.down ? w.sortBack : w.sortDown} onClick={() => setOrder((o) => (o?.by !== by ? { by, down: false } : o.down ? null : { by, down: true }))}>
      {text}
      {order?.by === by && (
        <span className={order.down ? "" : "rotate-180"}>
          <Icon n="down" s={10} />
        </span>
      )}
    </button>
  );
  return (
    <section className={`frame ${act ? "act" : ""}`} data-panel="sources" aria-label={w.title}>
      <div className="tabs">
        <div className="tab">{w.title}</div>
      </div>
      <Peek view={view} lanes={lanes} sel={sel} file={file} go={go} />
      <div className="row border-b border-line text-[12px] text-sub">
        <span />
        {head("name", w.name)}
        {head("camera", w.camera)}
        {head("start", w.start)}
        <span />
      </div>
      <div className="scroll min-h-0 flex-1" role="listbox" aria-label={w.title}>
        <button type="button" role="option" aria-selected={sel.kind === "air"} className={`row pick ${sel.kind === "air" ? "chosen" : ""}`} onClick={() => choose({ kind: "air" })}>
          <span className="text-sub">
            <Icon n="switcher" />
          </span>
          <span>{t.iso}</span>
          <span>{w.cameras(show.cameras.length)}</span>
          <span>{clock.tc(show.origin).slice(0, 8)}</span>
          <span />
        </button>
        {sorted(view.files, order).map((f) => {
          const at = when(f, clock, show.origin);
          const on = sel.kind === "file" && sel.id === f.id;
          const ok = f.used && (f.state === "matched" || f.state === "hand");
          const tone = at.warn ? "text-warn" : ok ? "text-original" : f.state === "working" ? "text-text" : "text-sub";
          const mark = f.used ? sign[f.state] : undefined;
          return (
            <button key={f.id} type="button" role="option" aria-selected={on} title={said(f.note) ? `${f.name}\n${said(f.note)}` : f.path} className={`row pick ${on ? "chosen" : ""} ${ok || at.warn || f.state === "working" ? "" : "text-sub"}`} onClick={() => open(f.id)} onContextMenu={(e) => (choose({ kind: "file", id: f.id }), right(e, () => clipMenu(commands.current)))}>
              <span className={tone}>
                <Icon n="video" />
              </span>
              <span>{f.name}</span>
              <span>{f.camera ?? ""}</span>
              <span className={at.warn ? "text-warn" : ""}>{at.text}</span>
              <span className="text-warn">{mark && <Icon n={mark} />}</span>
            </button>
          );
        })}
        {view.files.length === 0 && (
          <button type="button" className="block w-full px-5 py-6 text-center hover:bg-hover" title={w.press} onClick={() => pick(true)}>
            <span className="block font-semibold">{w.drop}</span>
            <span className="hint mt-1 block">{w.dropHint}</span>
          </button>
        )}
      </div>
      <div className="flex h-8 flex-none items-center gap-1 border-t border-line px-1.5">
        <IconButton n="add" s={16} label={w.addFiles} onClick={() => pick(false)} />
        <IconButton n="folder" s={16} label={w.addFolder} onClick={() => pick(true)} />
        <span className="flex-1" />
        <IconButton n="trash" s={16} label={w.remove} why={w.removeWhy} className="text-sub" disabled={!file} onClick={() => file && api.remove(file.id)} />
      </div>
    </section>
  );
}

/** 選んでいる物の、小さい絵と素性 */
function Peek({ view, lanes, sel, file, go }: { view: View; lanes: Lanes; sel: Sel; file?: File; go: (k: number) => void }) {
  const show = view.show!;
  let [cam, at] = [0, Math.floor(show.total / 2)];
  let lines = [t.iso, t.join([t.media.camerasLong(show.cameras.length), `${show.width}×${show.height} ${rateLabel(show)}`]), t.duration((show.total * show.den) / show.num)];
  if (file) {
    const i = file.info;
    lines = [file.name, t.join([file.camera !== null ? t.camera(file.camera) : "", i ? `${i.width}×${i.height} ${rateLabel(i)}${i.interlaced ? "i" : "p"}` : ""].filter(Boolean)), i ? t.duration(i.seconds) : ""];
    if (file.camera !== null && file.span) [cam, at] = [file.camera, Math.floor((Math.max(0, file.span[0]) + Math.min(show.total, file.span[1])) / 2)];
    else cam = -1;
  } else if (sel.kind === "camera") {
    cam = sel.n;
    const mine = lanes.cameras[sel.n]?.filter((b) => b.fill === "original") ?? [];
    lines = [t.camera(sel.n), show.cameras.find((c) => c.n === sel.n)?.name ?? "", mine.length ? "" : t.media.none];
  }
  const seen = cam >= 0 && at >= 0 && at < show.total;
  const body = (
    <>
      <span className="block h-[63px] w-28 flex-none bg-black">{seen && <img key={`${show.pictures}-${cam}-${at}`} src={thumbUrl(cam, at, 126, false)} alt="" draggable={false} className="block h-[63px] w-28" />}</span>
      <span className="min-w-0 leading-[18px]">
        <b className="block truncate font-semibold">{lines[0]}</b>
        <span className="block truncate">{lines[1]}</span>
        <span className="block truncate">{lines[2]}</span>
      </span>
    </>
  );
  const look = "flex h-20 w-full flex-none gap-3 border-b border-line p-2 text-left";
  return seen ? (
    <button type="button" className={`${look} hover:bg-hover`} title={`${lines[0]}\n${t.media.peek}`} onClick={() => go(at)}>
      {body}
    </button>
  ) : (
    <div data-says className={look} title={lines[0]}>
      {body}
    </div>
  );
}
