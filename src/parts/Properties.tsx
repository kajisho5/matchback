import { useEffect, useRef, useState } from "react";
import type { File, Lanes, Sel, View } from "../api";
import { api } from "../api";
import { Clock, fpsOf, rateLabel, typed } from "../clock";
import { Icon, IconButton } from "../icons";
import { said, t } from "../words";

/** ISO収録と違うフレームレートを、どう見せるか */
export function rateNote(file: { num: number; den: number }, show: { num: number; den: number }): string {
  const r = (show.num * file.den) / (show.den * file.num);
  if (Math.abs(r - 1) < 1e-6) return t.props.same;
  if (Math.abs(r - Math.round(r)) < 1e-6) return t.props.times(Math.round(r));
  if (Math.abs(1 / r - Math.round(1 / r)) < 1e-6) return t.props.every(Math.round(1 / r));
  return t.props.nearest;
}

/** クロックのずれ。1時間あたりの秒 */
export function driftNote(d: number): string {
  const s = Math.abs(d);
  if (s < 0.01) return t.props.negligible;
  return (d > 0 ? t.props.fast : t.props.slow)(s < 0.1 ? s.toFixed(2) : s.toFixed(1));
}

export function Properties({ view, lanes, sel, act }: { view: View; lanes: Lanes; sel: Sel; act: boolean }) {
  const file = sel.kind === "file" ? view.files.find((f) => f.id === sel.id) : undefined;
  return (
    <section className={`frame ${act ? "act" : ""}`} data-panel="props" aria-label={t.props.title}>
      <div className="tabs">
        <div className="tab">{t.props.title}</div>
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
  const w = t.props;
  return (
    <>
      <Head text={f.name} open={{ label: w.reveal, path: f.path }} />
      <div className="pt-2">
        <Prop l={w.camera}>
          {ready ? (
            <span className="relative block">
              <select id="camera" className={`menu ${f.camera === null ? "text-warn" : ""}`} aria-label={w.camera} value={f.camera ?? ""} onChange={(e) => {
                  api.camera(f.id, Number(e.target.value));
                  // 選んだ後の矢印キーで、カメラが変わってしまわないように
                  e.target.blur();
                }}>
                {f.camera === null && <option value="">{w.choose}</option>}
                {show.cameras.map((c) => (
                  <option key={c.n} value={c.n}>
                    {c.name && !/^Camera \d+$/.test(c.name) ? t.named(c.n, c.name) : t.camera(c.n)}
                  </option>
                ))}
                {show.bare && <option value={freeCamera(show.cameras)}>{w.newCamera(freeCamera(show.cameras))}</option>}
              </select>
              <span className="pointer-events-none absolute top-1.5 right-2">
                <Icon n="down" s={12} />
              </span>
            </span>
          ) : (
            <span className="text-sub">{f.state === "failed" || f.state === "gone" ? "–" : w.auto}</span>
          )}
        </Prop>
        {i && (
          <>
            <Prop l={w.rate}>
              {t.join([rateLabel(i), rateNote(i, show)])}
              {i.uneven && <span className="hint block">{w.vfr}</span>}
            </Prop>
            {!i.sound && <Prop l={w.audio}>{w.noAudio}</Prop>}
          </>
        )}
      </div>
      {f.state === "failed" || f.state === "gone" ? (
        <div className="group">
          <div className="c text-warn">{f.state === "gone" ? w.offline : w.failed}</div>
          <p className="hint px-3">{f.state === "gone" ? w.offlineHint : said(f.note)}</p>
        </div>
      ) : (
        <div className="group">
          <div className="c">{w.sync}</div>
          <Prop l={w.start}>{ready && f.span ? <Start f={f} clock={clock} origin={show.origin} /> : <span className="hint">{f.state === "working" ? w.syncing : w.notYet}</span>}</Prop>
          {ready && (
            <Prop l={w.accuracy}>
              <Fit f={f} />
            </Prop>
          )}
          {f.overlap > 0 && (
            <Prop l={w.overlap}>
              <span>{t.duration(f.overlap / fpsOf(show))}</span>
              <span className="hint block">{w.overlapHint}</span>
            </Prop>
          )}
          {ready && (
            <Prop>
              <button type="button" className="btn" onClick={() => api.retry(f.id)}>
                {w.resync}
              </button>
            </Prop>
          )}
        </div>
      )}
      {ready && (
        <div className="group">
          <div className="c">{w.clock}</div>
          <Prop l={w.drift}>
            {bad ? (
              <>
                {w.driftLater}
                <span className="hint block">{w.driftLaterHint}</span>
              </>
            ) : f.drift === null ? (
              <>
                {f.points > 0 ? w.driftNone : w.driftFailed}
                <span className="hint block">{f.points > 0 ? w.driftNoneHint : w.driftFailedHint}</span>
              </>
            ) : (
              <>
                {driftNote(f.drift)}
                <span className="hint block">{w.slips(f.slips)}</span>
              </>
            )}
          </Prop>
        </div>
      )}
      <label className="mx-5 mt-4 flex items-center gap-2">
        <input type="checkbox" className="tick" checked={f.used} onChange={(e) => api.use(f.id, e.target.checked)} />
        {w.use}
      </label>
      <p className="hint mx-5 pl-[22px]">{w.useHint}</p>
    </>
  );
}

/** まだ使っていない、いちばん小さいカメラの番号 */
function freeCamera(cameras: { n: number }[]): number {
  let n = 1;
  while (cameras.some((c) => c.n === n)) n++;
  return n;
}

function Fit({ f }: { f: File }) {
  const w = t.props;
  const moved = f.shift !== 0 && f.state !== "undecided" ? <span className="hint block">{w.moved(f.shift)}</span> : null;
  if (f.state === "undecided") return <span className="text-warn">{w.failedSync}</span>;
  if (f.state === "hand")
    return (
      <>
        {w.byHand}
        <span className="hint block">{w.byHandHint}</span>
        {moved}
      </>
    );
  return (
    <>
      {w.within}
      <span className="hint block">{w.points(f.points)}</span>
      {moved}
    </>
  );
}

/** 開始TC。打ち込んで動かせる */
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
    const at = typed(clock, origin, text);
    setWrong(at === null);
    if (at !== null) api.startAt(f.id, at);
  };
  return (
    <>
      <input
        ref={ref}
        className="field font-mono"
        aria-label={t.props.start}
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
      {wrong && <span className="block pt-1 text-[12px] text-warn">{t.props.startHint}</span>}
    </>
  );
}

function OfCamera({ view, lanes, n }: { view: View; lanes: Lanes; n: number }) {
  const show = view.show!;
  const bars = lanes.cameras[n] ?? [];
  const sum = (k: string) => bars.filter((b) => b.fill === k).reduce((a, b) => a + b.b - b.a, 0) / fpsOf(show);
  const mine = view.files.filter((f) => f.camera === n && f.used);
  const w = t.props;
  return (
    <>
      <Head text={t.camera(n)} />
      <div className="pt-2">
        <Prop l={w.label}>{show.cameras.find((c) => c.n === n)?.name || "–"}</Prop>
        <Prop l={w.originals}>
          {mine.length ? w.count(mine.length) : w.noneYet}
          {!mine.length && <span className="hint block">{w.noneHint}</span>}
        </Prop>
        <Prop l={w.replaced}>{t.duration(sum("original"))}</Prop>
        {!show.bare && <Prop l={w.still}>{t.duration(sum("live") + sum("undecided"))}</Prop>}
      </div>
    </>
  );
}

function OfShow({ view }: { view: View }) {
  const show = view.show!;
  const clock = new Clock(show, show.drop);
  const w = t.props;
  return (
    <>
      <Head text={show.name} open={{ label: w.revealShow, path: show.root }} />
      <div className="pt-2">
        <Prop l={w.cameras}>{t.media.cameras(show.cameras.length)}</Prop>
        <Prop l={w.format}>
          {show.width}×{show.height} {rateLabel(show)}
        </Prop>
        <Prop l={w.start}>
          <span className="font-mono text-[12px]">{clock.tc(show.origin)}</span>
        </Prop>
        <Prop l={w.duration}>{t.duration(show.total / fpsOf(show))}</Prop>
        <Prop l={w.cuts}>{show.cuts.length}</Prop>
      </div>
      {show.notes.length > 0 && (
        <div className="group">
          <div className="c">{w.notes}</div>
          {show.notes.map((n) => (
            <p key={n.en} className="hint px-3 pb-1">
              {said(n)}
            </p>
          ))}
        </div>
      )}
      {show.sound && <p className="hint mx-5 mt-4">{w.pgmAudio}</p>}
    </>
  );
}
