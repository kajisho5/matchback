import { useEffect, useRef, useState } from "react";
import type { File, Lanes, Sel, View } from "../api";
import { api } from "../api";
import { Clock, fpsOf, length, rateLabel } from "../clock";
import { Icon, IconButton } from "../icons";

/** 収録と違うフレームレートを、どう見せるか */
export function rateNote(file: { num: number; den: number }, show: { num: number; den: number }): string {
  const r = (show.num * file.den) / (show.den * file.num);
  if (Math.abs(r - 1) < 1e-6) return "収録と同じ";
  if (Math.abs(r - Math.round(r)) < 1e-6) return `同じコマを${Math.round(r)}回ずつ`;
  if (Math.abs(1 / r - Math.round(1 / r)) < 1e-6) return `${Math.round(1 / r)}コマに1コマを使う`;
  return "近いコマを使う";
}

/** 時計のずれ。1時間あたりの秒 */
export function driftNote(d: number): string {
  const s = Math.abs(d);
  return s < 0.01 ? "ほとんどずれない" : `1時間で${s < 0.1 ? s.toFixed(2) : s.toFixed(1)}秒${d > 0 ? "速い" : "遅い"}`;
}

export function Properties({ view, lanes, sel }: { view: View; lanes: Lanes; sel: Sel }) {
  const file = sel.kind === "file" ? view.files.find((f) => f.id === sel.id) : undefined;
  return (
    <section className="frame" aria-label="プロパティ">
      <div className="tabs">
        <div className="tab">プロパティ</div>
      </div>
      <div className="scroll min-h-0 flex-1 pb-3">{file ? <OfFile key={file.id} view={view} f={file} /> : sel.kind === "camera" ? <OfCamera view={view} lanes={lanes} n={sel.n} /> : <OfShow view={view} />}</div>
    </section>
  );
}

function Head({ text, open }: { text: string; open?: { label: string; path: string } }) {
  return (
    <h2 className="flex h-10 items-center justify-between gap-2 border-b border-line pr-2 pl-3 text-[15px] font-semibold">
      <span className="truncate" title={text}>
        {text}
      </span>
      {open && <IconButton n="folder" s={16} label={open.label} className="text-sub" onClick={() => api.reveal(open.path)} />}
    </h2>
  );
}

function Prop({ l, children }: { l?: string; children: React.ReactNode }) {
  return (
    <div className="prop">
      <span className="l">{l}</span>
      <div className="min-w-0 py-1 leading-5">{children}</div>
    </div>
  );
}

function OfFile({ view, f }: { view: View; f: File }) {
  const show = view.show!;
  const clock = new Clock(show, show.drop);
  const ready = f.state === "matched" || f.state === "hand" || f.state === "undecided";
  const bad = f.state === "undecided";
  const i = f.info;
  return (
    <>
      <Head text={f.name} open={{ label: "ファイルの場所を開く", path: f.path }} />
      <div className="pt-2">
        <Prop l="カメラ">
          {ready ? (
            <span className="relative block">
              <select id="camera" className={`menu ${f.camera === null ? "text-warn" : ""}`} aria-label="カメラ" value={f.camera ?? ""} onChange={(e) => {
                  api.camera(f.id, Number(e.target.value));
                  // 選んだ後の矢印キーで、カメラが変わってしまわないように
                  e.target.blur();
                }}>
                {f.camera === null && <option value="">選んでください</option>}
                {show.cameras.map((c) => (
                  <option key={c.n} value={c.n}>
                    {c.n}カメ{c.name && !/^Camera \d+$/.test(c.name) ? `（${c.name}）` : ""}
                  </option>
                ))}
              </select>
              <span className="pointer-events-none absolute top-1.5 right-2">
                <Icon n="down" s={12} />
              </span>
            </span>
          ) : (
            <span className="text-sub">{f.state === "failed" || f.state === "gone" ? "–" : "絵で見分けます"}</span>
          )}
        </Prop>
        {i && (
          <>
            <Prop l="フレーム">
              {rateLabel(i)}、{rateNote(i, show)}
            </Prop>
            {(!i.sound || i.uneven) && <Prop l="中身">{[!i.sound && "音は入っていません", i.uneven && "コマの間隔がそろっていません"].filter(Boolean).join("。")}</Prop>}
          </>
        )}
      </div>
      {f.state === "failed" || f.state === "gone" ? (
        <div className="group">
          <div className="c text-warn">{f.state === "gone" ? "ファイルが見つかりません" : "この素材は使えません"}</div>
          <p className="hint px-3">{f.state === "gone" ? "ディスクが外れているか、場所が変わっています。つなぎ直すか、場所を選び直してください。" : f.note}</p>
        </div>
      ) : (
        <div className="group">
          <div className="c">位置</div>
          <Prop l="始まり">{ready && f.span ? <Start f={f} clock={clock} origin={show.origin} /> : <span className="hint">{f.state === "working" ? "合わせています" : "まだ合わせていません"}</span>}</Prop>
          {ready && (
            <Prop l="合い具合">
              <Fit f={f} />
            </Prop>
          )}
          {f.overlap > 0 && (
            <Prop l="重なり">
              <span>{length(f.overlap / fpsOf(show))}</span>
              <span className="hint block">前の素材と重なる所は、先に始まったほうを使います。</span>
            </Prop>
          )}
          {ready && (
            <Prop>
              <button type="button" className="btn" onClick={() => api.retry(f.id)}>
                自動で合わせ直す
              </button>
            </Prop>
          )}
        </div>
      )}
      {ready && (
        <div className="group">
          <div className="c">カメラの時計</div>
          <Prop l="ずれ">
            {bad ? (
              <>
                まだ測れません
                <span className="hint block">位置が決まると、自動で測ります。</span>
              </>
            ) : f.drift === null ? (
              <>
                {f.points > 0 ? "見つかりません" : "測れませんでした"}
                <span className="hint block">{f.points > 0 ? "短い素材では、ずれが出ません。" : "動きの少ない素材では、測れないことがあります。"}</span>
              </>
            ) : (
              <>
                {driftNote(f.drift)}
                <span className="hint block">{slipNote(f.slips)}</span>
              </>
            )}
          </Prop>
        </div>
      )}
      <label className="mx-5 mt-4 flex items-center gap-2">
        <input type="checkbox" className="tick" checked={f.used} onChange={(e) => api.use(f.id, e.target.checked)} />
        この素材を使う
      </label>
      <p className="hint mx-5 pl-[22px]">外すと、ここは収録のままになります。</p>
    </>
  );
}

export function slipNote([off, on]: [number, number]): string {
  if (off + on === 0) return "合わせ直しは要りませんでした。";
  const a = off ? `映っていない間に、${off}か所で1コマ合わせ直しました。` : "";
  const b = on ? `映っている間に、${on}か所で1コマ合わせ直しました。` : "";
  return a + b;
}

function Fit({ f }: { f: File }) {
  const moved = f.shift !== 0 && f.state !== "undecided" ? <span className="hint block">そこから手で{Math.abs(f.shift)}コマ{f.shift > 0 ? "後ろ" : "前"}へ動かしています。</span> : null;
  if (f.state === "undecided") return <span className="text-warn">決められませんでした</span>;
  if (f.state === "hand")
    return (
      <>
        手で決めた位置
        <span className="hint block">絵では確かめられませんでした。</span>
        {moved}
      </>
    );
  return (
    <>
      1コマ以内
      <span className="hint block">{f.points}か所を絵で確かめました。</span>
      {moved}
    </>
  );
}

/** 始まりの時刻。打ち込んで動かせる */
function Start({ f, clock, origin }: { f: File; clock: Clock; origin: number }) {
  const now = clock.tc(origin + f.span![0]);
  const [text, setText] = useState(now);
  const [wrong, setWrong] = useState(false);
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (document.activeElement !== ref.current) setText(now);
  }, [now]);
  const put = () => {
    if (text === now) return setWrong(false);
    const n = clock.frame(text);
    setWrong(n === null);
    if (n !== null) {
      // 日付をまたぐ収録では、本番に近いほうの日と読む
      const half = clock.day / 2;
      api.startAt(f.id, ((((n - origin + half) % clock.day) + clock.day) % clock.day) - half);
    }
  };
  return (
    <>
      <input
        ref={ref}
        className="field font-mono"
        aria-label="始まりの時刻"
        spellCheck={false}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => {
          put();
          if (clock.frame(text) === null) setText(now);
          setWrong(false);
        }}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.nativeEvent.isComposing) return;
          if (e.key === "Enter") put();
          if (e.key === "Escape") {
            setText(now);
            setWrong(false);
          }
        }}
      />
      {wrong && <span className="block pt-1 text-[12px] text-warn">「14:04:02;07」のように書いてください。</span>}
    </>
  );
}

function OfCamera({ view, lanes, n }: { view: View; lanes: Lanes; n: number }) {
  const show = view.show!;
  const bars = lanes.cameras[n] ?? [];
  const sum = (k: string) => bars.filter((b) => b.fill === k).reduce((a, b) => a + b.b - b.a, 0) / fpsOf(show);
  const mine = view.files.filter((f) => f.camera === n && f.used);
  return (
    <>
      <Head text={`${n}カメ`} />
      <div className="pt-2">
        <Prop l="名前">{show.cameras.find((c) => c.n === n)?.name || "–"}</Prop>
        <Prop l="元素材">
          {mine.length ? `${mine.length}本` : "入っていません"}
          <span className="hint block">{mine.length ? "" : "このカメラは、スイッチャーの収録のまま使います。"}</span>
        </Prop>
        <Prop l="替わった所">{length(sum("original"))}</Prop>
        <Prop l="収録のまま">{length(sum("live") + sum("undecided"))}</Prop>
      </div>
    </>
  );
}

function OfShow({ view }: { view: View }) {
  const show = view.show!;
  const clock = new Clock(show, show.drop);
  return (
    <>
      <Head text={show.name} open={{ label: "収録フォルダを開く", path: show.root }} />
      <div className="pt-2">
        <Prop l="カメラ">{show.cameras.length}台</Prop>
        <Prop l="映像">
          {show.width}×{show.height} {rateLabel(show)}
        </Prop>
        <Prop l="始まり">
          <span className="font-mono text-[12px]">{clock.tc(show.origin)}</span>
        </Prop>
        <Prop l="長さ">{length(show.total / fpsOf(show))}</Prop>
        <Prop l="カット">{show.cuts.length}</Prop>
      </div>
      {show.notes.length > 0 && (
        <div className="group">
          <div className="c">気を付けること</div>
          {show.notes.map((n) => (
            <p key={n} className="hint px-3 pb-1">
              {n}
            </p>
          ))}
        </div>
      )}
      <p className="hint mx-5 mt-4">音は、収録の本線の音をそのまま使います。</p>
    </>
  );
}
