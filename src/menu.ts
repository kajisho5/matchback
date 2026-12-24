// メニューの中身と、キーの割り当て。Windowsのメニュー、Macの画面上端のメニュー、右クリック、ヘルプの一覧が、全部ここを使う。
import type { Recent } from "./api";
import { MAC } from "./platform";
import { t } from "./words";

type Id = keyof typeof t.menu.items;
/** できること1つ。why は、いまできない理由。on は、印を付ける項目の、いまの向き */
export type Can = { run: () => void; why?: string; on?: boolean };
export type Commands = Partial<Record<string, Can>>;

export type Act = { id: string; label: string; key?: string; off: boolean; why?: string; on?: boolean };
/** 形は src-tauri/src/menu.rs の Item と同じ */
export type Entry = "-" | Act | { label: string; items: Entry[] } | { role: string; label: string };
export type Menu = { label: string; items: Entry[] };

/** Mod は、Macでは command、Windowsでは Ctrl */
const KEYS: Partial<Record<Id, string>> = {
  open: "Mod+O",
  files: "Mod+I",
  folder: "Mod+Shift+I",
  save: "Mod+S",
  saveas: "Mod+Shift+S",
  send: "Mod+Enter",
  close: "Mod+Shift+W",
  quit: MAC ? "Mod+Q" : "Alt+F4",
  undo: "Mod+Z",
  redo: "Mod+Shift+Z",
  settings: "Mod+,",
  zoomin: "Mod+=",
  zoomout: "Mod+-",
  zoomfit: "Mod+0",
  help: MAC ? "Mod+Shift+/" : "F1",
};

/** キーの書き方を、そのパソコンの見た目に直す */
export function keyLabel(key: string): string {
  const k = key.split("+");
  if (!MAC) return k.map((x) => ({ Mod: "Ctrl" })[x] ?? x).join("+");
  const last = k.pop()!;
  const on = (x: string) => k.includes(x);
  return `${on("Alt") ? "⌥" : ""}${on("Shift") ? "⇧" : ""}${on("Mod") ? "⌘" : ""}${{ Enter: "↩" }[last] ?? last}`;
}

/** 押されたキーに当たる項目。Macでは、画面上端のメニューが受け取るので使わない */
export function pressed(e: Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "shiftKey">): string | undefined {
  let k = e.key.length === 1 ? e.key.toUpperCase() : e.key;
  let shift = e.shiftKey;
  // 「＋」の場所はキーボードによって違う。日本語配列では「；」と同じキー
  if (e.ctrlKey && ["+", ";", "="].includes(k)) [k, shift] = ["=", false];
  const all = [e.ctrlKey && "Mod", e.altKey && "Alt", shift && "Shift", k].filter(Boolean).join("+");
  if (all === "Mod+Y") return "redo";
  return Object.entries(KEYS).find(([id, x]) => x === all && id !== "quit")?.[0];
}

function item(c: Commands, id: Id): Act {
  const mine = c[id];
  return { id, label: t.menu.items[id], key: KEYS[id], off: !mine || mine.why !== undefined, why: mine ? mine.why : t.menu.why.show, on: mine?.on };
}
const role = (r: keyof typeof t.menu.roles): Entry => ({ role: r, label: t.menu.roles[r] });

export function menus(c: Commands, recents: Recent[]): Menu[] {
  const m = t.menu;
  const of = (...ids: (Id | "-")[]): Entry[] => ids.map((id) => (id === "-" ? id : item(c, id)));
  const recent: Entry = {
    label: m.items.recents,
    items: recents.length ? [...recents.map((r, i) => ({ id: `recent:${i}`, label: r.name, off: !r.here, why: r.here ? undefined : t.start.gone })), "-", item(c, "forget")] : [{ id: "none", label: m.none, off: true }],
  };
  const file = [...of("open"), recent, ...of("-", "folder", "files", "-", "save", "saveas", "-", "send", "fcpxml", "premiere", "-", "close")];
  const edit = of("undo", "redo", "-");
  const clip = of("use", "resync", "relink", "remove");
  const view = of("wipe", "-", "zoomin", "zoomout", "zoomfit");
  const help = of("help", "keys", "-", "releases", "report", "log");
  if (!MAC)
    return [
      { label: m.file, items: [...file, ...of("quit")] },
      { label: m.edit, items: [...edit, ...clip, ...of("-", "settings")] },
      { label: m.view, items: view },
      { label: m.help, items: [...help, ...of("-", "update", "about")] },
    ];
  return [
    { label: "matchback", items: [...of("about", "update", "-", "settings", "-"), role("hide"), role("hideothers"), role("showall"), ...of("-", "quit")] },
    { label: m.file, items: [...file, role("closewindow")] },
    { label: m.edit, items: [...edit, role("cut"), role("copy"), role("paste"), role("selectall"), "-", ...clip] },
    { label: m.view, items: [...view, "-", role("fullscreen")] },
    { label: m.window, items: [role("minimize"), role("maximize")] },
    { label: m.help, items: help },
  ];
}

/** 素材を右クリックしたとき */
export const clipMenu = (c: Commands): Entry[] => (["use", "resync", "relink", "-", "reveal", "-", "remove"] as const).map((id) => (id === "-" ? id : item(c, id)));

/** ヘルプに出す、キーの一覧 */
export function keyList(): [string, string][] {
  const k = t.help.keys;
  const alt = MAC ? "⌥" : "Alt+";
  const shift = MAC ? "⇧" : "Shift+";
  const own: [string, string][] = [
    [k.play, k.space],
    [k.frame, "← / →"],
    [k.second, `${shift}← / →`],
    [k.cut, "↑ / ↓"],
    [k.ends, "Home / End"],
    [k.offset, `${alt}← / →`],
    [k.offsetSec, `${alt}${shift}← / →`],
    [k.wipe, "W"],
    [k.zoom, "＋ / −"],
    [k.remove, "Delete"],
  ];
  const ids = Object.keys(KEYS) as Id[];
  return [...own, ...ids.map((id): [string, string] => [t.menu.items[id].replace(/…$/, ""), keyLabel(KEYS[id]!)])];
}
