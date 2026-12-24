// 「次は」の1行を決める。いまの状態から、言うことと、押せることを1つに絞る。
import type { File, View } from "./api";

export type Act = "pick" | "pause" | "resume" | "decide" | "drop" | "relocate" | "send" | "send-anyway" | "to-new" | "to-open" | "stop" | "premiere" | "fcpxml";
/** why は、まだ押せない理由。あるものは灰色になる */
export type Button = { act: Act; label: string; go?: boolean; why?: string };
export type Next = { mark: "次は" | "作業中" | "できました"; text: string; part?: number | null; file?: number; buttons: Button[]; far: Button[] };

/** 位置を決める相手になる素材 */
export const usable = (f: File) => f.used && f.state !== "failed" && f.state !== "gone";
export const settled = (f: File) => f.state === "matched" || f.state === "hand";
const busy = (f: File) => f.used && (f.state === "reading" || f.state === "waiting" || f.state === "working");

const PREMIERE: Button = { act: "premiere", label: "Premiere用に書き出す…" };

const STEPS = {
  opening: "DaVinciを開いています。1分ほどかかることがあります。",
  rendering: "DaVinciが書き出し中です。終わったら続きを送ります。",
  window: "DaVinciで開いている別の画面（設定など）を閉じると、続きを送ります。",
  asking: "素材を、DaVinciに確かめてもらっています。",
  loading: "DaVinciに読み込ませています。",
};

export function next(v: View, to: "open" | "new", chosen: number | null): Next {
  if (v.opening) return { mark: "作業中", text: "スイッチャーの収録を読んでいます。", buttons: [], far: [] };
  if (!v.show) return { mark: "次は", text: `スイッチャーの収録フォルダを入れます。${v.held ? `カメラの元素材は、${v.held}本を預かっています。` : ""}`, buttons: [{ act: "pick", label: "フォルダを選ぶ…", go: true }], far: [] };
  // 読み込みの途中でやめると中身が欠けるので、そこだけは待ってもらう
  if (v.sending) return { mark: "作業中", text: STEPS[v.sending], part: null, buttons: v.sending === "loading" ? [] : [{ act: "stop", label: "やめる" }], far: [] };

  const used = v.files.filter(usable);
  const left = used.filter(busy);
  if (used.length === 0) {
    const text = v.files.length === 0 ? "カメラの元素材を入れます。" : "使える元素材がありません。カメラの元素材を入れます。";
    return { mark: "次は", text, buttons: [{ act: "pick", label: "フォルダを選ぶ…", go: true }], far: [] };
  }
  if (v.paused && left.length > 0) {
    return { mark: "次は", text: `合わせる作業を止めています。残りは${left.length}本です。`, buttons: [{ act: "resume", label: "続ける", go: true }], far: [send(v, "残りを合わせると送れます")] };
  }
  if (left.length > 0 || v.job) {
    const now = v.job && v.files.find((f) => f.id === v.job?.file);
    const text = !v.ready
      ? "収録の本線の音を聞いています。"
      : !now
        ? "元素材の中身を読んでいます。"
        : now.state === "working"
          ? `${now.name}を合わせています。${used.length > 1 ? `${used.length}本のうち${used.length - left.length + 1}本目です。` : ""}`
          : `${now.name}の位置を、絵で確かめています。`;
    return { mark: "作業中", text, part: v.job?.part ?? null, file: now?.id, buttons: [{ act: "pause", label: "やめる" }], far: [send(v, "全部合わせ終わると送れます")] };
  }
  const gone = v.files.find((f) => f.used && f.state === "gone");
  if (gone) return { mark: "次は", text: `${gone.name}が見つかりません。場所を選び直します。`, file: gone.id, buttons: [{ act: "relocate", label: "場所を選ぶ…", go: true }, { act: "drop", label: "この素材は使わない" }], far: [send(v)] };

  const open = used.filter((f) => f.state === "undecided");
  const it = open.find((f) => f.id === chosen) ?? open[0];
  if (it) {
    const text = it.camera === null ? `${it.name}のカメラを、右の欄で選びます。${it.note}` : `${it.name}の位置を決めます。${it.note}`;
    const buttons: Button[] = [{ act: "drop", label: "この素材は使わない" }];
    if (it.camera !== null) buttons.unshift({ act: "decide", label: "この位置で決める", go: true });
    return { mark: "次は", text, file: it.id, buttons, far: used.some(settled) ? [v.davinci?.state === "missing" ? send(v) : { act: "send-anyway", label: "決めずにDaVinciに送る…" }] : [] };
  }
  if (v.sent && !v.changed) {
    return { mark: "できました", text: `DaVinciの「${v.sent.project}」に「${v.sent.timeline}」が入りました。`, buttons: [], far: [{ act: "send", label: "もう一度送る" }, PREMIERE] };
  }
  return finish(v, to);
}

/** 送るボタン。DaVinciが無ければ、ファイルに書き出す */
function send(v: View, why?: string): Button {
  if (v.davinci?.state === "missing") return { act: "fcpxml", label: "ファイルに書き出す…", why };
  return { act: "send", label: "DaVinciに送る", why };
}

/** いま、書き出しや送信ができるか。Macのメニューの項目も、これに合わせる */
export const ready = (n: Next) => [...n.buttons, ...n.far].some((b) => !b.why && ["send", "send-anyway", "premiere", "fcpxml"].includes(b.act));

function finish(v: View, to: "open" | "new"): Next {
  const d = v.davinci;
  const go = { ...send(v), go: true };
  if (d?.state === "missing") return { mark: "次は", text: "このパソコンにDaVinci Resolveが見つかりません。編集ソフトで読み込むファイルを書き出します。", buttons: [{ ...go, label: "DaVinci用に書き出す…" }], far: [PREMIERE] };
  if (d?.state === "closed") return { mark: "次は", text: "DaVinciを開いて、新しいプロジェクトにこのタイムラインを送ります。", buttons: [go], far: [PREMIERE] };
  if (d?.state === "open" && d.project !== null) {
    if (to === "new") return { mark: "次は", text: "DaVinciに新しいプロジェクトを作って、このタイムラインを送ります。", buttons: [go, { act: "to-open", label: "開いているプロジェクトに足す" }], far: [PREMIERE] };
    const text = d.project ? `DaVinciで開いている「${d.project}」に、このタイムラインを足します。` : "DaVinciで開いている、まだ名前の無いプロジェクトに、このタイムラインを足します。";
    return { mark: "次は", text, buttons: [go, { act: "to-new", label: "新しいプロジェクトにする" }], far: [PREMIERE] };
  }
  return { mark: "次は", text: "DaVinciに新しいプロジェクトを作って、このタイムラインを送ります。", buttons: [go], far: [PREMIERE] };
}
