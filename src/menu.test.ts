import { describe, expect, it } from "vitest";
import { type Act, type Entry, keyLabel, keyList, menus, pressed } from "./menu";

const key = (k: string, more: object = {}) => pressed({ key: k, ctrlKey: true, altKey: false, shiftKey: false, ...more });
const acts = (all: Entry[]): Act[] => all.flatMap((e) => (e === "-" ? [] : "items" in e ? acts(e.items) : "id" in e ? [e] : []));

describe("メニュー", () => {
  it("押されたキーから、項目を見つける", () => {
    expect(key("s")).toBe("save");
    expect(key("S", { shiftKey: true })).toBe("saveas");
    expect(key("z")).toBe("undo");
    expect(key("y")).toBe("redo");
    expect(key("Enter")).toBe("send");
    expect(key("F1", { ctrlKey: false })).toBe("help");
    expect(key("s", { ctrlKey: false })).toBeUndefined();
  });

  it("日本語配列でも、拡大のキーが効く", () => {
    expect(key("=")).toBe("zoomin");
    expect(key("+", { shiftKey: true })).toBe("zoomin");
    expect(key(";")).toBe("zoomin");
    expect(key("-")).toBe("zoomout");
  });

  it("使えない項目には、理由が付く", () => {
    const all = menus({ open: { run() {} }, undo: { run() {}, why: "取り消せる操作はありません" } }, []).flatMap((m) => acts(m.items));
    for (const a of all.filter((a) => a.off && a.id !== "none")) expect(a.why, a.id).toBeTruthy();
    expect(all.find((a) => a.id === "open")?.off).toBe(false);
  });

  it("同じキーを、2つの項目に割り当てない", () => {
    const keys = keyList().map((k) => k[1]);
    expect(new Set(keys).size).toBe(keys.length);
    expect(keyLabel("Mod+Shift+S")).toBe("Ctrl+Shift+S");
  });
});
