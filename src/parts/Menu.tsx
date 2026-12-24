// アプリの中に出すメニュー。Windowsのメニューの列と、右クリック。Macの画面上端のメニューは src-tauri/src/menu.rs
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Icon } from "../icons";
import type { Entry, Menu } from "../menu";
import { keyLabel } from "../menu";

/** 出す場所。左上の角と、右に入らないときに合わせる左の端 */
type Place = { x: number; y: number; left?: number };

const text = (e: Exclude<Entry, "-">) => e.label;
const off = (e: Entry) => e !== "-" && "off" in e && e.off;

/** 開いているメニュー1枚。矢印キーでも選べる */
function List({ items, at, run, back, turn }: { items: Entry[]; at: Place; run: (id: string) => void; back: () => void; turn?: (d: -1 | 1) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<[number, number] | null>(null);
  const [on, setOn] = useState<number | null>(null);
  const [sub, setSub] = useState<{ i: number; at: Place } | null>(null);

  // 画面の外へはみ出さない所に置く
  useLayoutEffect(() => {
    const [w, h] = [box.current!.offsetWidth, box.current!.offsetHeight];
    const x = at.x + w <= innerWidth - 4 ? at.x : Math.max(4, (at.left ?? innerWidth - 4) - w);
    setPlace([x, Math.max(4, Math.min(at.y, innerHeight - 4 - h))]);
  }, [at.x, at.y, at.left]);
  useEffect(() => {
    if (!sub) box.current?.focus({ preventScroll: true });
  }, [sub]);

  const enter = (i: number) => {
    const e = items[i];
    if (e === "-" || off(e)) return;
    if ("id" in e) return run(e.id);
    if (!("items" in e)) return;
    const r = box.current!.children[i].getBoundingClientRect();
    setSub({ i, at: { x: r.right - 3, y: r.top - 5, left: r.left + 3 } });
  };
  const step = (d: -1 | 1) => {
    const n = items.length;
    let i = on ?? (d > 0 ? -1 : n);
    for (let k = 0; k < n; k++) {
      i = (i + d + n) % n;
      if (items[i] !== "-" && !off(items[i])) return setOn(i);
    }
  };
  const key = (e: React.KeyboardEvent) => {
    e.stopPropagation();
    const go: Record<string, () => void> = {
      ArrowDown: () => step(1),
      ArrowUp: () => step(-1),
      ArrowRight: () => (on !== null && items[on] !== "-" && "items" in (items[on] as object) ? enter(on) : turn?.(1)),
      ArrowLeft: () => (turn ? turn(-1) : back()),
      Enter: () => on !== null && enter(on),
      " ": () => on !== null && enter(on),
      Escape: back,
      Tab: back,
    };
    if (go[e.key]) {
      e.preventDefault();
      go[e.key]();
    }
  };
  return (
    <>
      <div ref={box} role="menu" tabIndex={-1} className="fixed z-30 max-h-[calc(100vh-8px)] min-w-52 overflow-y-auto rounded-[7px] border border-strong bg-panel py-1 shadow-[0_10px_30px_rgb(0_0_0/0.55)] !outline-none" style={place ? { left: place[0], top: place[1] } : { visibility: "hidden" }} onKeyDown={key} onContextMenu={(e) => e.preventDefault()}>
        {items.map((e, i) => {
          if (e === "-") return <i key={i} data-says className="mx-0 my-1 block h-px bg-line" />;
          const act = "id" in e ? e : null;
          const more = "items" in e;
          const dim = off(e);
          return (
            <button
              key={i}
              type="button"
              tabIndex={-1}
              role={act?.on === undefined ? "menuitem" : "menuitemcheckbox"}
              aria-checked={act?.on}
              aria-disabled={dim}
              aria-haspopup={more ? "menu" : undefined}
              title={dim ? act?.why : undefined}
              className={`flex h-[26px] w-full items-center pr-3 pl-2 text-left whitespace-nowrap ${dim ? "text-sub opacity-60" : on === i || sub?.i === i ? "bg-ctl-hi" : ""}`}
              onPointerEnter={() => {
                setOn(dim ? null : i);
                if (more) enter(i);
                else setSub(null);
              }}
              onClick={() => enter(i)}
            >
              <span className="flex w-5 flex-none">{act?.on && <Icon n="ok" s={13} />}</span>
              <span className="max-w-72 truncate">{text(e)}</span>
              <span className="ml-auto pl-8 text-[12px] text-sub">{act?.key ? keyLabel(act.key) : more && <Icon n="right" s={12} />}</span>
            </button>
          );
        })}
      </div>
      {sub && <List items={(items[sub.i] as { items: Entry[] }).items} at={sub.at} run={run} back={() => setSub(null)} />}
    </>
  );
}

/** メニューを出している間、ほかを押したら閉じる */
function Outside({ close }: { close: () => void }) {
  useEffect(() => {
    const was = document.activeElement as HTMLElement | null;
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
      was?.focus?.({ preventScroll: true });
    };
  }, []); // eslint-disable-line
  return <div className="fixed inset-0 z-10" onPointerDown={close} onContextMenu={(e) => (e.preventDefault(), close())} />;
}

/** 右クリックで出すメニュー */
export function Popup({ items, at, run, close }: { items: Entry[]; at: Place; run: (id: string) => void; close: () => void }) {
  return (
    <>
      <Outside close={close} />
      <List items={items} at={at} run={(id) => (close(), run(id))} back={close} />
    </>
  );
}

/** Windowsの、窓の上端のメニュー */
export function MenuBar({ menus, run }: { menus: Menu[]; run: (id: string) => void }) {
  const [open, setOpen] = useState<number | null>(null);
  const bar = useRef<HTMLDivElement>(null);
  const button = (i: number) => bar.current?.children[i] as HTMLElement | undefined;
  const close = () => setOpen(null);

  // Altだけを押して離すと、メニューの列に移る
  useEffect(() => {
    let alone = false;
    const down = (e: KeyboardEvent) => (alone = e.key === "Alt" && !e.repeat);
    const up = (e: KeyboardEvent) => {
      if (e.key !== "Alt" || !alone || document.querySelector("dialog[open]")) return;
      e.preventDefault();
      document.documentElement.dataset.keys = "";
      button(0)?.focus();
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
    };
  }, []);

  const r = open === null ? undefined : button(open)?.getBoundingClientRect();
  const turn = (d: -1 | 1) => setOpen((o) => ((o ?? 0) + d + menus.length) % menus.length);
  return (
    <>
      <div ref={bar} role="menubar" aria-label="matchback" className={`-mb-1.5 flex h-8 flex-none items-center ${open === null ? "" : "relative z-20"}`}>
        {menus.map((m, i) => (
          <button
            key={m.label}
            type="button"
            role="menuitem"
            aria-haspopup="menu"
            aria-expanded={open === i}
            className={`h-6 rounded-[5px] px-2.5 hover:bg-ctl ${open === i ? "bg-ctl" : ""}`}
            onPointerDown={(e) => e.button === 0 && setOpen(open === i ? null : i)}
            onPointerEnter={() => open !== null && setOpen(i)}
            onClick={(e) => e.detail === 0 && setOpen(i)}
            onKeyDown={(e) => {
              const go: Record<string, () => void> = { ArrowRight: () => button((i + 1) % menus.length)?.focus(), ArrowLeft: () => button((i - 1 + menus.length) % menus.length)?.focus(), ArrowDown: () => setOpen(i), Escape: () => button(i)?.blur() };
              if (!go[e.key]) return;
              e.preventDefault();
              e.stopPropagation();
              go[e.key]();
            }}
          >
            {m.label}
          </button>
        ))}
      </div>
      {r && open !== null && (
        <>
          <Outside close={close} />
          <List key={open} items={menus[open].items} at={{ x: r.left, y: r.bottom + 2 }} run={(id) => (close(), run(id))} back={close} turn={turn} />
        </>
      )}
    </>
  );
}
