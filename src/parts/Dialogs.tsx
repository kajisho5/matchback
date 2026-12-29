import { useEffect, useState } from "react";
import icon from "../../brand/app-icon.svg";
import type { ExportAudio, Layout, Show, SendProblem, Trouble, View } from "../api";
import { api, usePrefs } from "../api";
import { Icon } from "../icons";
import type { Do } from "../next";
import { MAC } from "../platform";
import { said, t } from "../words";
import { Dialog, type Say } from "./Dialog";

/** 送れなかった理由と、直し方 */
function sending(p: SendProblem, act: (a: Do) => void, close: () => void, open: (name: string) => void): Say {
  const w = t.dialog;
  const again = { label: w.retry, go: true, run: () => (close(), act("send")) };
  const file = { label: w.file, run: () => (close(), act("fcpxml")) };
  const shut = { label: t.close, run: close };
  switch (p.why) {
    case "refused":
      return {
        title: w.refused,
        body: (
          <>
            <p>{w.refusedBody}</p>
            <div className="mt-4 rounded-[7px] bg-bar px-4 py-3 leading-6">
              {w.path.map((x, i) => (
                <span key={x}>
                  {i > 0 && <span className="mx-2 text-sub">›</span>}
                  {x}
                </span>
              ))}
              <div className="flex gap-4">
                <span className="text-sub">{w.setting}</span>
                <span className="font-semibold">{w.value}</span>
              </div>
            </div>
            <p className="hint mt-3">{[w.refusedFree, w.importHint].join(t.gap)}</p>
          </>
        ),
        buttons: [shut, file, again],
      };
    case "missing":
      return { title: w.missing, body: <p>{[w.missingBody, w.importHint].join(t.gap)}</p>, buttons: [shut, { ...file, go: true }] };
    case "quit":
      return { title: w.quit, body: <p>{w.quitBody}</p>, buttons: [shut, file, again] };
    case "stuck":
      return { title: w.stuck, body: <p>{w.stuckBody}</p>, buttons: [shut, file, again] };
    case "changed":
      return { title: w.changed(p.now), body: <p>{w.changedBody(p.now)}</p>, buttons: [shut, again] };
    case "unsaved":
      return { title: w.unsaved, body: <p>{w.unsavedBody}</p>, buttons: [shut, again] };
    case "cannot_save":
      return { title: w.cannotSave(p.project), body: <p>{w.cannotSaveBody}</p>, buttons: [shut, again] };
    case "cannot_open":
      return {
        title: w.cannotOpen,
        body: (
          <>
            <Names names={p.files} open={(n) => (close(), open(n))} />
            <p className="mt-3">{w.cannotOpenBody}</p>
          </>
        ),
        buttons: [shut, { label: w.cannotOpenGo, go: true, run: () => (close(), open(p.files[0])) }],
      };
    default:
      return {
        title: w.failed,
        body: p.why === "failed" && (
          <>
            {p.project && <p>{w.failedBody(p.project)}</p>}
            <p className="mt-3 text-sub">{w.answer(said(p.detail))}</p>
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
          <button type="button" className="tap w-full truncate px-2" title={t.dialog.pick} onClick={() => open(n)}>
            {n}
          </button>
        </li>
      ))}
      {names.length > 8 && <li className="px-2 text-sub">{t.dialog.more(names.length - 8)}</li>}
    </ul>
  );
}

export function TroubleDialog({ trouble, act, open = () => {} }: { trouble: Trouble; act: (a: Do) => void; open?: (name: string) => void }) {
  const w = t.dialog;
  const close = api.closeTrouble;
  const shut = { label: t.close, go: true, run: close };
  const pick = [{ label: t.close, run: close }, { label: t.next.choose, go: true, run: () => (close(), act("pick")) }];
  const say = (): Say => {
    switch (trouble.kind) {
      case "send":
        return sending(trouble.detail, act, close, open);
      case "show":
        return { title: w.show, body: <p>{said(trouble.detail)}</p>, buttons: pick };
      case "empty":
        return { title: w.empty, body: <p>{w.emptyBody}</p>, buttons: pick };
      case "update_read_only":
        return {
          title: w.updateLocation[trouble.detail].title,
          body: <p>{w.updateLocation[trouble.detail].body}</p>,
          buttons: [{ label: w.download, run: () => api.page("releases") }, shut],
        };
      case "update":
        return {
          title: w.update,
          body: <><p className="break-words">{w.updateBody(trouble.detail)}</p>{MAC && <p className="mt-3">{w.updateMac}</p>}</>,
          buttons: [{ label: w.download, run: () => api.page("releases") }, shut],
        };
      case "newest":
        return { title: w.newest, body: <p>{w.newestBody(trouble.detail)}</p>, buttons: [shut] };
      default:
        return { title: w[trouble.kind], body: <p>{said(trouble.detail)}</p>, buttons: [shut] };
    }
  };
  return <Dialog say={say()} close={close} />;
}

/** 送信とファイル書き出しで同じ音声を選ぶ。選択はこの収録を閉じるまで覚える。 */
export function AudioDialog({ show, output, initial, initialLayout, deliver, close }: {
  show: Show;
  output: "send" | "premiere" | "fcpxml";
  initial: ExportAudio;
  initialLayout: Layout;
  deliver: (mode: ExportAudio, layout: Layout) => void;
  close: () => void;
}) {
  const w = t.exportAudio;
  const [choice, setChoice] = useState(initial);
  const cameras = show.audio_cameras;
  const options: ExportAudio[] = [];
  if (show.sound) options.push("pgm");
  if (cameras) options.push("originals");
  if (cameras && show.sound) options.push("both");
  if (show.wav_cameras) options.push("wav");
  if (show.iso_cameras) options.push("iso");
  const mode = options.includes(choice) ? choice : options[0] ?? "pgm";
  const silent = options.length === 0;
  const [requestedLayout, setLayout] = useState<Layout>(initialLayout);
  const canEmbed = !silent && mode !== "wav";
  const layout = output === "premiere" || (!canEmbed && requestedLayout === "embedded") ? "separate" : requestedLayout;
  const info = { pgm: w.pgm, originals: w.originals(cameras), both: w.both(cameras), wav: w.wav(show.wav_cameras), iso: w.iso(show.iso_cameras) };
  const say: Say = {
    title: w.title,
    body: (
      <div className="mt-4">
        {options.length > 1 ? (
          <div className="relative">
            <select aria-label={w.title} className="menu" value={mode} onChange={(e) => setChoice(e.target.value as ExportAudio)}>
              {options.map((m) => <option key={m} value={m}>{w.labels[m]}</option>)}
            </select>
            <span className="pointer-events-none absolute top-1.5 right-2"><Icon n="down" s={12} /></span>
          </div>
        ) : (
          <p className={silent ? "text-warn" : ""}>{silent ? w.silent : w.labels[mode]}</p>
        )}
        {!silent && <p className="mt-3 text-sub" aria-live="polite">{info[mode]}</p>}
        {output !== "premiere" && (
          <div className="mt-5">
            <label className="block" htmlFor="timeline-layout">{w.layout}</label>
            <div className="relative mt-2">
              <select id="timeline-layout" className="menu" value={layout} onChange={(e) => setLayout(e.target.value as Layout)}>
                <option value="separate">{w.separate}</option>
                {canEmbed && <option value="embedded">{w.embedded}</option>}
                <option value="tracks">{w.tracks}</option>
              </select>
              <span className="pointer-events-none absolute top-1.5 right-2"><Icon n="down" s={12} /></span>
            </div>
            <p className="mt-3 text-sub" aria-live="polite">
              {layout === "tracks" ? w.tracksHint : mode === "wav" ? w.wavSeparateHint
                : layout === "separate" ? (silent ? w.videoOnly : w.separateHint)
                : mode === "pgm" ? w.pgmAngle : mode === "iso" ? w.inputAngles : w.cameraAngles}
            </p>
          </div>
        )}
      </div>
    ),
    buttons: [{ label: t.cancel, run: close }, { label: output === "send" ? t.next.send : t.next[output], go: true, run: () => deliver(mode, layout) }],
  };
  return <Dialog say={say} close={close} width={500} />;
}

/** 書き出せたことと、読み込み方 */
export function WroteDialog({ kind, path, close }: { kind: "premiere" | "fcpxml"; path: string; close: () => void }) {
  const w = t.dialog;
  const say: Say = {
    title: w.wrote,
    body: (
      <>
        <button type="button" className="tap -mx-2 max-w-full truncate px-2 font-mono text-[12px] text-sub" title={`${path}\n${w.wroteHint}`} onClick={() => api.reveal(path)}>
          {path}
        </button>
        <p className="mt-3">{kind === "premiere" ? w.wrotePremiere : w.importHint}</p>
        <p className="hint mt-3">{w.wroteKeep}</p>
      </>
    ),
    buttons: [{ label: w.reveal, run: () => (api.reveal(path), close()) }, { label: t.close, go: true, run: close }],
  };
  return <Dialog say={say} close={close} />;
}

/** 要確認の素材を残したまま送るとき */
export function AnywayDialog({ names, close, send, open }: { names: string[]; close: () => void; send: () => void; open: (name: string) => void }) {
  const say: Say = {
    title: t.dialog.anyway,
    body: <Names names={names} open={(n) => (close(), open(n))} />,
    buttons: [{ label: t.cancel, run: close }, { label: t.dialog.anywayGo, go: true, run: () => (close(), send()) }],
  };
  return <Dialog say={say} close={close} />;
}

/** 閉じる、終わる、別の物を開く前に、送信と、保存していない変更をどうするかを聞く */
export function LeaveDialog({ view, name, save, go, cancel }: { view: View; name: string; save: () => Promise<boolean>; go: () => void; cancel: () => void }) {
  const w = t.dialog;
  const [sure, setSure] = useState(false);
  const busy = view.sending !== null && !sure;
  const dirty = view.project?.dirty === true;
  useEffect(() => {
    if (!busy && !dirty) go();
  }, [busy, dirty]); // eslint-disable-line
  if (busy) return <Dialog key="busy" close={cancel} say={{ title: w.leave, body: <p>{w.leaveBody}</p>, buttons: [{ label: t.cancel, run: cancel }, { label: w.leaveGo, go: true, run: () => setSure(true) }] }} />;
  if (!dirty) return null;
  return <Dialog key="dirty" close={cancel} say={{ title: w.ask(name), body: <p>{w.askBody}</p>, buttons: [{ label: w.dont, left: true, run: go }, { label: t.cancel, run: cancel }, { label: w.save, go: true, run: () => void save() }] }} />;
}

/** 設定。変えたら、すぐに効く */
export function SettingsDialog({ close }: { close: () => void }) {
  const w = t.settings;
  const prefs = usePrefs();
  const [size, setSize] = useState<number | null>(null);
  const measure = () => void api.cacheSize().then(setSize);
  useEffect(measure, []);
  const line = "grid grid-cols-[120px_minmax(0,1fr)] items-center gap-x-4 border-t border-line py-3 first:border-0";
  const say: Say = {
    title: w.title,
    body: (
      <div className="mt-2">
        <div className={line}>
          <label htmlFor="lang" className="text-sub">
            {w.language}
          </label>
          <span className="relative w-56">
            <select id="lang" className="menu" value={prefs.lang} onChange={(e) => api.setPrefs({ ...prefs, lang: e.target.value as typeof prefs.lang })}>
              <option value="auto">{w.auto}</option>
              <option value="ja">日本語</option>
              <option value="en">English</option>
            </select>
            <span className="pointer-events-none absolute top-1.5 right-2">
              <Icon n="down" s={12} />
            </span>
          </span>
        </div>
        <div className={line}>
          <span className="text-sub">{w.update}</span>
          <label className="flex items-center gap-2">
            <input type="checkbox" className="tick" checked={prefs.check} onChange={(e) => api.setPrefs({ ...prefs, check: e.target.checked })} />
            {w.check}
          </label>
          <span className="col-start-2 mt-2">
            <button type="button" className="btn" onClick={() => (close(), api.checkUpdate())}>
              {w.checkNow}
            </button>
          </span>
        </div>
        <div className={line}>
          <span className="text-sub">{w.cache}</span>
          <span className="flex items-center gap-3">
            <span className="min-w-36">{w.cacheBody(size === null ? "…" : size < 1e6 ? `${Math.ceil(size / 1e3)} KB` : `${(size / 1e6).toFixed(1)} MB`)}</span>
            <button type="button" className="btn" disabled={!size} title={size ? undefined : t.menu.none} onClick={() => void api.clearCache().then(measure)}>
              {w.clear}
            </button>
          </span>
        </div>
      </div>
    ),
    buttons: [{ label: t.close, go: true, run: close }],
  };
  return <Dialog say={say} close={close} />;
}

export function AboutDialog({ close }: { close: () => void }) {
  const w = t.about;
  const [version, setVersion] = useState("");
  useEffect(() => void api.version().then(setVersion), []);
  const say: Say = {
    title: w.title,
    body: (
      <div className="mt-3 flex gap-5">
        <img src={icon} alt="" width={80} height={80} className="h-20 w-20 flex-none" draggable={false} />
        <div>
          <p>{w.version(version)}</p>
          <p className="mt-2">{w.what}</p>
          <p className="hint mt-2">{w.copyright}</p>
          <div className="mt-4 flex gap-2">
            <button type="button" className="btn" onClick={() => api.page("home")}>
              {w.home}
            </button>
            <button type="button" className="btn" onClick={() => api.page("releases")}>
              {w.releases}
            </button>
            <button type="button" className="btn" onClick={api.licenses}>
              {w.licenses}
            </button>
          </div>
        </div>
      </div>
    ),
    buttons: [{ label: t.close, go: true, run: close }],
  };
  return <Dialog say={say} close={close} width={560} />;
}
