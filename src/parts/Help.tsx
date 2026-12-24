import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import { useLang } from "../api";
import { keyList } from "../menu";
import { t } from "../words";
import type { Block } from "../words/help";

/** ヘルプの窓。左で選び、右で読む。ネットにつながっていなくても読める */
export function Help({ first }: { first: string }) {
  useLang();
  const all = t.help.sections;
  const [at, setAt] = useState(all.some((s) => s.id === first) ? first : all[0].id);
  const page = useRef<HTMLElement>(null);
  useEffect(() => {
    const off = listen<string>("section", (e) => setAt(e.payload));
    return () => void off.then((f) => f());
  }, []);
  useEffect(() => {
    if (page.current) page.current.scrollTop = 0;
  }, [at]);
  const now = all.find((s) => s.id === at) ?? all[0];
  return (
    <div className="grid h-full grid-cols-[232px_minmax(0,1fr)]">
      <nav className="scroll border-r border-line bg-bar py-3" aria-label={t.help.title}>
        {all.map((s) => (
          <button key={s.id} type="button" aria-current={s === now} className={`flex h-8 w-full items-center px-4 text-left ${s === now ? "chosen" : "hover:bg-hover"}`} onClick={() => setAt(s.id)}>
            {s.title}
          </button>
        ))}
      </nav>
      <article ref={page} className="scroll px-10 py-8 text-[14px] leading-[1.75] select-text">
        <div className="max-w-[640px]">
          <h1 className="mb-5 text-[22px] leading-8 font-semibold">{now.title}</h1>
          {now.blocks.map((b, i) => (
            <Part key={i} b={b} />
          ))}
        </div>
      </article>
    </div>
  );
}

function Part({ b }: { b: Block }) {
  if ("p" in b) return <p className="mb-4">{b.p}</p>;
  if ("h" in b) return <h2 className="mt-7 mb-1.5 text-[15px] font-semibold">{b.h}</h2>;
  if ("note" in b) return <p className="my-5 rounded-[7px] bg-panel px-4 py-3 text-sub">{b.note}</p>;
  if ("steps" in b)
    return (
      <ol className="mb-5">
        {b.steps.map(([head, text], i) => (
          <li key={head} className="grid grid-cols-[28px_minmax(0,1fr)] border-t border-line py-3 first:border-0">
            <span className="text-sub">{i + 1}</span>
            <span>
              <b className="block font-semibold">{head}</b>
              <span className="text-sub">{text}</span>
            </span>
          </li>
        ))}
      </ol>
    );
  if ("colors" in b)
    return (
      <ul className="mb-5">
        {b.colors.map(([c, text]) => (
          <li key={c} className="flex items-center gap-3 py-0.5">
            <i className={`h-1 w-8 flex-none ${{ original: "bg-original", live: "bg-live", warn: "bg-warn" }[c]}`} />
            {text}
          </li>
        ))}
      </ul>
    );
  if ("table" in b || "keys" in b) {
    const keys = "keys" in b;
    return (
      <table className="mb-5 w-full border-collapse">
        <tbody>
          {(keys ? keyList() : b.table).map(([l, r]) => (
            <tr key={l + r} className="border-t border-line first:border-0">
              <th scope="row" className={`py-2 pr-6 text-left align-top font-normal ${keys ? "" : "w-36 text-sub"}`}>
                {l}
              </th>
              <td className={`py-2 ${keys ? "text-right whitespace-nowrap text-sub" : ""}`}>{r}</td>
            </tr>
          ))}
        </tbody>
      </table>
    );
  }
  return <Map />;
}

/** 窓の見取り図 */
function Map() {
  const w = t.help.window;
  const box = (name: string, text: string, className: string) => (
    <div className={`flex flex-col justify-center rounded-[6px] border border-line bg-panel px-3 py-2 leading-5 ${className}`}>
      {name && <b className="text-[13px] font-semibold">{name}</b>}
      <span className="text-[12px] text-sub">{text}</span>
    </div>
  );
  return (
    <div className="mb-6 grid grid-cols-[1fr_1.7fr_1fr] gap-1 rounded-[10px] bg-ground p-1">
      {box("", `${t.next.mark.next}${t.gap || "："}${w.next}`, "col-span-3")}
      {box(t.media.title, w.media, "h-32")}
      {box(t.monitor.title, w.monitor, "")}
      {box(t.props.title, w.props, "")}
      {box(t.timeline.title, w.timeline, "col-span-3 h-20")}
      {box("", w.status, "col-span-3")}
    </div>
  );
}
