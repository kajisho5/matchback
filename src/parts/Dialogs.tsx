import { useEffect, useRef } from "react";
import type { SendProblem, Trouble } from "../api";
import { api } from "../api";
import type { Act } from "../next";

type Say = { title: string; body?: React.ReactNode; buttons: { label: string; go?: boolean; run: () => void }[] };

const RESOLVE_IMPORT = "DaVinciの「ファイル」メニューから「読み込み」＞「タイムライン」と進んで、そのファイルを選びます。";

/** 送れなかった理由と、直し方 */
function sending(p: SendProblem, act: (a: Act) => void, close: () => void, open: (name: string) => void): Say {
  const again = { label: "もう一度送る", go: true, run: () => (close(), act("send")) };
  const file = { label: "ファイルに書き出す…", run: () => (close(), act("fcpxml")) };
  const shut = { label: "閉じる", run: close };
  switch (p.why) {
    case "refused":
      return {
        title: "DaVinciが、外からの指示を受け付けない設定です",
        body: (
          <>
            <p>DaVinciで次の設定を変えて保存してから、もう一度送ってください。</p>
            <div className="mt-4 rounded-[7px] bg-bar px-4 py-3 leading-6">
              環境設定<Sep />
              システム
              <Sep />
              一般
              <div className="flex gap-4">
                <span className="text-sub">外部スクリプトに使用</span>
                <span className="font-semibold">ローカル</span>
              </div>
            </div>
            <p className="hint mt-3">無料のDaVinciは、外からの指示を受け付けません。ファイルに書き出してください。{RESOLVE_IMPORT}</p>
          </>
        ),
        buttons: [shut, file, again],
      };
    case "missing":
      return { title: "このパソコンにDaVinci Resolveが見つかりません", body: <p>ファイルに書き出すと、ほかのパソコンのDaVinciでも読み込めます。{RESOLVE_IMPORT}</p>, buttons: [shut, { ...file, go: true }] };
    case "quit":
      return { title: "送っている途中で、DaVinciが閉じました", body: <p>DaVinciから案内が出ていれば、先に閉じてください。もう一度送ると、DaVinciを開くところから始めます。</p>, buttons: [shut, again] };
    case "stuck":
      return { title: "DaVinciが、起動の途中で止まっています", body: <p>DaVinciの画面に案内が出ていないかを見てください。編集の画面か、プロジェクトの一覧が出たら、もう一度送ってください。</p>, buttons: [shut, file, again] };
    case "changed":
      return {
        title: p.now ? `DaVinciで開いているプロジェクトが「${p.now}」に変わっています` : "DaVinciで、足す先のプロジェクトが開いていません",
        body: <p>{p.now ? "このまま送ると、いま開いているほうに足します。" : "このまま送ると、新しいプロジェクトを作ります。"}</p>,
        buttons: [shut, again],
      };
    case "unsaved":
      return { title: "DaVinciに、まだ保存していないプロジェクトがあります", body: <p>新しいプロジェクトに切り替えると、そちらの作業が消えるおそれがあります。DaVinciで保存してから、もう一度送ってください。</p>, buttons: [shut, again] };
    case "cannot_save":
      return { title: `DaVinciで「${p.project}」を保存できませんでした`, body: <p>切り替える前に保存しようとしましたが、DaVinciが受け付けませんでした。DaVinciで保存できるかを確かめてから、もう一度送ってください。</p>, buttons: [shut, again] };
    case "cannot_open":
      return {
        title: "DaVinciが開けない素材があります",
        body: (
          <>
            <Names names={p.files} open={(n) => (close(), open(n))} />
            <p className="mt-3">「この素材を使う」の印を外すと、そこは収録のままで送れます。</p>
          </>
        ),
        buttons: [shut, { label: "その素材を選ぶ", go: true, run: () => (close(), open(p.files[0])) }],
      };
    default:
      return {
        title: "DaVinciに送れませんでした",
        body: p.why === "failed" && (
          <>
            {p.project && <p>送り先は「{p.project}」です。途中までできた物は、片付けてあります。</p>}
            <p className="mt-3 text-sub">DaVinciの返事：{p.detail}</p>
          </>
        ),
        buttons: [shut, file, again],
      };
  }
}

/** 素材の名前の一覧。押すと、窓を閉じてその素材を選ぶ */
function Names({ names, open }: { names: string[]; open: (name: string) => void }) {
  return (
    <ul className="rounded-[7px] bg-bar px-2 py-2 leading-6">
      {names.slice(0, 8).map((n) => (
        <li key={n}>
          <button type="button" className="tap w-full truncate px-2" title="この素材を選ぶ" onClick={() => open(n)}>
            {n}
          </button>
        </li>
      ))}
      {names.length > 8 && <li className="px-2 text-sub">ほか{names.length - 8}本</li>}
    </ul>
  );
}

const Sep = () => <span className="mx-2 text-sub">›</span>;

export function TroubleDialog({ trouble, act, open = () => {} }: { trouble: Trouble; act: (a: Act) => void; open?: (name: string) => void }) {
  const close = api.closeTrouble;
  const say: Say =
    trouble.kind === "send"
      ? sending(trouble.detail, act, close, open)
      : {
          title: { show: "スイッチャーの収録を読めませんでした", prepare: "合わせる準備ができませんでした", export: "書き出せませんでした", update: "新しいバージョンを入れられませんでした", newest: "いまのバージョンが、いちばん新しい物です" }[trouble.kind],
          body: <p>{trouble.kind === "update" ? `あとでもう一度試してください。いまのバージョンは、このまま使えます。（${trouble.detail}）` : trouble.kind === "newest" ? `バージョン${trouble.detail}です。` : trouble.detail}</p>,
          buttons: trouble.kind === "show" ? [{ label: "閉じる", run: close }, { label: "フォルダを選ぶ…", go: true, run: () => (close(), act("pick")) }] : [{ label: "閉じる", go: true, run: close }],
        };
  return <Dialog say={say} close={close} />;
}

/** 書き出せたことと、読み込み方 */
export function WroteDialog({ kind, path, close }: { kind: "premiere" | "fcpxml"; path: string; close: () => void }) {
  const say: Say = {
    title: "書き出しました",
    body: (
      <>
        <button type="button" className="tap -mx-2 max-w-full truncate px-2 font-mono text-[12px] text-sub" title={`${path}\n押すと、このファイルの場所を開きます`} onClick={() => api.reveal(path)}>
          {path}
        </button>
        <p className="mt-3">{kind === "premiere" ? "Premiereの「ファイル」メニューから「読み込み」を選んで、このファイルを開きます。マルチカムのシーケンスと、カメラを段に分けたシーケンスの2つが入っています。" : RESOLVE_IMPORT}</p>
        <p className="hint mt-3">素材のファイルは動かさないでください。動かすと、編集ソフトで素材が見つからなくなります。</p>
      </>
    ),
    buttons: [{ label: "場所を開く", run: () => (api.reveal(path), close()) }, { label: "閉じる", go: true, run: close }],
  };
  return <Dialog say={say} close={close} />;
}

/** 決まっていない素材を残したまま送るとき */
export function AnywayDialog({ names, close, send, open }: { names: string[]; close: () => void; send: () => void; open: (name: string) => void }) {
  const say: Say = {
    title: "決まっていない素材は、スイッチャーの収録のままになります",
    body: <Names names={names} open={(n) => (close(), open(n))} />,
    buttons: [{ label: "やめる", run: close }, { label: "このまま送る", go: true, run: () => (close(), send()) }],
  };
  return <Dialog say={say} close={close} />;
}

function Dialog({ say, close }: { say: Say; close: () => void }) {
  const box = useRef<HTMLDialogElement>(null);
  const go = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const d = box.current!;
    if (!d.open) d.showModal();
    go.current?.focus({ preventScroll: true });
  }, []);
  return (
    <dialog
      ref={box}
      aria-label={say.title}
      className="m-auto w-[600px] rounded-[10px] border border-line bg-panel p-6 leading-[1.5] text-text shadow-[0_16px_48px_rgb(0_0_0/0.6)] backdrop:bg-black/60"
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
      onKeyDown={(e) => e.stopPropagation()}
    >
      <h2 className="mb-2 text-[15px] font-semibold">{say.title}</h2>
      {say.body}
      <div className="mt-6 flex justify-end gap-2">
        {say.buttons.map((b) => (
          <button key={b.label} ref={b.go ? go : undefined} type="button" className={`btn big ${b.go ? "go" : ""}`} onClick={b.run}>
            {b.label}
          </button>
        ))}
      </div>
    </dialog>
  );
}
