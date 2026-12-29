// 「次は」の1行を決める。いまの状態から、言うことと、押せることを1つに絞る。
import type { File, View } from "./api";
import { said, t } from "./words";

export type Do = "pick" | "pick-pgm" | "pause" | "resume" | "decide" | "drop" | "relocate" | "send" | "send-anyway" | "to-new" | "to-open" | "stop" | "premiere" | "fcpxml";
/** why は、まだ押せない理由。あるものは灰色になる */
export type Button = { act: Do; label: string; go?: boolean; why?: string };
export type Next = { mark: "next" | "working" | "done"; text: string; part?: number | null; file?: number; buttons: Button[]; far: Button[] };

/** 位置を決める相手になる素材 */
export const usable = (f: File) => f.used && f.state !== "failed" && f.state !== "gone";
export const settled = (f: File) => f.state === "matched" || f.state === "hand";
const busy = (f: File) => f.used && (f.state === "reading" || f.state === "waiting" || f.state === "working");

const premiere = (): Button => ({ act: "premiere", label: t.next.premiere });
const pick = (): Button => ({ act: "pick", label: t.next.choose, go: true });

export function next(v: View, to: "open" | "new", chosen: number | null): Next {
  const w = t.next;
  if (v.opening) return { mark: "working", text: w.opening, buttons: [], far: [] };
  if (!v.show) return { mark: "next", text: w.recording(v.held), buttons: [pick(), { act: "pick-pgm", label: w.choosePgm }], far: [] };
  // 読み込みの途中で止めると中身が欠けるので、そこだけは待ってもらう
  if (v.sending && typeof v.sending === "object") {
    const { done, total } = v.sending.checking;
    return { mark: "working", text: w.checkingMedia(done, total), part: done / total, buttons: [{ act: "stop", label: t.cancel }], far: [] };
  }
  if (v.sending) return { mark: "working", text: w.step[v.sending], part: null, buttons: v.sending === "loading" ? [] : [{ act: "stop", label: t.cancel }], far: [] };

  const used = v.files.filter(usable);
  const left = used.filter(busy);
  const gone = v.files.find((f) => f.used && f.state === "gone");
  if (!v.show.bare && !v.files.length && (v.show.wav_cameras || v.show.iso_cameras)) {
    if (v.sent && !v.changed) return { mark: "done", text: w.sent(v.sent.project, v.sent.timeline), buttons: [], far: [{ act: "send", label: w.again }, premiere()] };
    const target = finish(v, to);
    return { mark: "next", text: target.buttons.length > 1 ? target.text : w.isoReady, buttons: [pick()], far: [send(v), ...target.buttons.slice(1), premiere()] };
  }
  if (used.length === 0 && !gone) return { mark: "next", text: v.files.length === 0 ? w.originals : w.unusable, buttons: [pick()], far: [] };
  if (v.paused && left.length > 0) return { mark: "next", text: w.paused(left.length), buttons: [{ act: "resume", label: w.resume, go: true }], far: [send(v, w.waitRest)] };
  if (left.length > 0 || (v.job && !v.cutting)) {
    const now = v.job && v.files.find((f) => f.id === v.job?.file);
    const text = !v.ready ? w.audio : !now ? w.reading : now.state === "working" ? w.syncing(now.name, used.length - left.length + 1, used.length) : w.checking(now.name);
    return { mark: "working", text, part: v.job?.part ?? null, file: now?.id, buttons: [{ act: "pause", label: w.pause }], far: [send(v, w.waitAll)] };
  }
  // 位置の決まった素材だけで、先にカットを見つける。要確認の素材は、そのあとで聞く
  if (v.cutting) {
    if (v.paused) return { mark: "next", text: w.cutPaused, buttons: [{ act: "resume", label: w.resume, go: true }], far: [send(v, w.waitCuts)] };
    return { mark: "working", text: w.cutting, part: v.job?.part ?? 0, buttons: [{ act: "pause", label: w.pause }], far: [send(v, w.waitCuts)] };
  }
  if (gone) return { mark: "next", text: w.offline(gone.name), file: gone.id, buttons: [{ act: "relocate", label: w.relink, go: true }, { act: "drop", label: w.skip }], far: used.some(settled) ? [send(v)] : [] };

  const open = used.filter((f) => f.state === "undecided");
  const it = open.find((f) => f.id === chosen) ?? open[0];
  if (it) {
    const text = [it.camera === null ? w.camera(it.name) : w.position(it.name), said(it.note)].filter(Boolean).join(t.gap);
    const buttons: Button[] = [{ act: "drop", label: w.skip }];
    if (it.camera !== null) buttons.unshift({ act: "decide", label: w.confirm, go: true });
    return { mark: "next", text, file: it.id, buttons, far: used.some(settled) ? [v.davinci?.state === "missing" ? send(v) : { act: "send-anyway", label: w.anyway }] : [] };
  }
  if (v.sent && !v.changed) return { mark: "done", text: w.sent(v.sent.project, v.sent.timeline), buttons: [], far: [{ act: "send", label: w.again }, premiere()] };
  return finish(v, to);
}

/** 送るボタン。DaVinciが無ければ、ファイルに書き出す */
function send(v: View, why?: string): Button {
  if (v.davinci?.state === "missing") return { act: "fcpxml", label: t.next.file, why };
  return { act: "send", label: t.next.send, why };
}

/** いま、書き出しや送信ができない理由。できるなら undefined。メニューの項目も、これに合わせる */
export function blocked(n: Next): string | undefined {
  const all = [...n.buttons, ...n.far].filter((b) => ["send", "send-anyway", "premiere", "fcpxml"].includes(b.act));
  if (all.some((b) => b.why === undefined)) return undefined;
  return all[0]?.why ?? t.menu.why.sync;
}

function finish(v: View, to: "open" | "new"): Next {
  const w = t.next;
  const d = v.davinci;
  const go = { ...send(v), go: true };
  const say = (text: string, ...buttons: Button[]): Next => ({ mark: "next", text, buttons, far: [premiere()] });
  if (d?.state === "missing") return say(w.missing, { ...go, label: w.fcpxml });
  if (d?.state === "closed") return say(w.closed, go);
  if (d?.state === "open" && d.project !== null) return to === "new" ? say(w.fresh, go, { act: "to-open", label: w.toOpen }) : say(w.open(d.project), go, { act: "to-new", label: w.toNew });
  return say(w.fresh, go);
}
