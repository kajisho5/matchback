// 窓の外枠。題名、メニュー、キーの割り当てを受け持つ。
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { type Recent, api } from "../api";
import { type Commands, type Entry, menus, pressed } from "../menu";
import { MAC } from "../platform";
import { t } from "../words";
import { MenuBar, Popup } from "./Menu";

type Open = (e: React.MouseEvent, items: () => Entry[]) => void;
const Right = createContext<Open>(() => {});
/** 右クリックのメニューを出す。中身は、押した物を選び終えてから作る */
export const useRightClick = () => useContext(Right);

const writing = () => document.activeElement instanceof HTMLInputElement && document.activeElement.type !== "checkbox";

export function Shell({ title, dirty, commands, recents, children }: { title: string; dirty: boolean; commands: Commands; recents: Recent[]; children: React.ReactNode }) {
  const now = useRef(commands);
  now.current = commands;
  const run = useCallback((id: string) => {
    // 知らせの窓が出ている間は、先に答えてもらう
    if (document.querySelector("dialog[open]") && id !== "quit") return;
    // 数字を打ち込んでいる間の「取り消す」は、その文字に効かせる
    if ((id === "undo" || id === "redo") && writing()) return void document.execCommand(id);
    const c = now.current[id];
    if (c && c.why === undefined) c.run();
  }, []);

  const all = menus(commands, recents);
  const shape = JSON.stringify(all);
  useEffect(() => {
    if (MAC) api.menu(all);
  }, [shape]); // eslint-disable-line
  useEffect(() => {
    const off = MAC ? listen<string>("menu", (e) => run(e.payload)) : undefined;
    return () => void off?.then((f) => f());
  }, [run]);
  useEffect(() => {
    if (MAC) return;
    const f = (e: KeyboardEvent) => {
      const id = e.isComposing ? undefined : pressed(e);
      if (!id || (writing() && (id === "undo" || id === "redo"))) return;
      e.preventDefault();
      run(id);
    };
    window.addEventListener("keydown", f);
    return () => window.removeEventListener("keydown", f);
  }, [run]);

  useEffect(() => {
    void getCurrentWindow().setTitle(MAC || title === "matchback" ? title : `${dirty ? "*" : ""}${title} - matchback`);
  }, [title, dirty]);

  const [pop, setPop] = useState<{ at: { x: number; y: number }; items: () => Entry[] } | null>(null);
  const open = useCallback<Open>((e, items) => {
    e.preventDefault();
    setPop({ at: { x: e.clientX, y: e.clientY }, items });
  }, []);

  return (
    <Right.Provider value={open}>
      <div className="flex h-full flex-col gap-1.5 px-1.5">
        {MAC ? (
          <header data-tauri-drag-region className="-mx-1.5 -mb-1.5 flex h-8 flex-none items-center justify-center gap-2 font-medium text-sub">
            <span className="pointer-events-none max-w-[60%] truncate">{title}</span>
            {dirty && <span className="pointer-events-none font-normal">— {t.menu.edited}</span>}
          </header>
        ) : (
          <MenuBar menus={all} run={run} />
        )}
        {children}
      </div>
      {pop && <Popup at={pop.at} items={pop.items()} run={run} close={() => setPop(null)} />}
    </Right.Provider>
  );
}
