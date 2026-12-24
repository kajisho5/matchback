import { Fragment } from "react";
import { Icon, type IconName } from "../icons";

type Row = [IconName, number, string, string, ("drop" | "head" | "")?, string?];

const LEFT: Row[] = [
  ["folder", 0, "公演の名前", "これをドロップ", "drop", "text-yellow"],
  ["doc", 1, "公演の名前.drp", "切り替えの記録"],
  ["video", 1, "公演の名前 01.mp4", "本線"],
  ["folder", 1, "Video ISO Files", "カメラごとの映像"],
  ["folder", 1, "Audio Source Files", "音"],
];
const RIGHT: Row[] = [
  ["folder", 0, "1カメ", "", "head"],
  ["video", 1, "A001_0821.MOV", "", "", "text-original"],
  ["folder", 0, "2カメ", "", "head"],
  ["video", 1, "C0001.MP4", "", "", "text-original"],
  ["video", 1, "C0002.MP4", "", "", "text-original"],
];

/** 何も入っていないときの画面。どのフォルダを入れるかを、中身の見本で示す */
export function Start({ over, held, pick }: { over: boolean; held: number; pick: () => void }) {
  return (
    <>
      <div className="grid min-h-0 flex-1 grid-cols-2 gap-1.5">
        <Drop tab="スイッチャーの収録" act head="いちばん外側のフォルダをドロップ" hint="スイッチャーが作ったままの形で入れてください。" rows={LEFT} foot="いまは、ATEMのISO収録に対応しています。" pick={pick} />
        <Drop tab="カメラの元素材" act={over || held > 0} head={held ? `${held}本を預かりました` : "全カメラぶんをまとめてドロップ"} hint={held ? "スイッチャーの収録を入れると、合わせ始めます。足りないカメラがあれば、続けてドロップできます。" : "名前はそのままで大丈夫です。カメラは自動で見分けます。"} rows={RIGHT} pick={pick} />
      </div>
      <Ghost />
    </>
  );
}

/** これから並ぶ物の影。カットの長さの並び（コマ）と、そこに映るカメラ */
const CUTS: [number, number][] = [[312, 1], [286, 3], [307, 2], [450, 1], [435, 4], [414, 3], [229, 2], [438, 4], [436, 1], [252, 2], [257, 3], [304, 1], [257, 4], [325, 2], [358, 1], [340, 3], [360, 0], [255, 2], [405, 4], [468, 1], [232, 2], [335, 3], [322, 2], [353, 4], [381, 1], [279, 3], [210, 2]];
const TOTAL = CUTS.reduce((a, c) => a + c[0], 0);

function Ghost() {
  let at = 0;
  const cuts = CUTS.map(([n, cam]) => {
    const c = { left: `${(at / TOTAL) * 100}%`, width: `calc(${(n / TOTAL) * 100}% - 1px)`, cam };
    at += n;
    return c;
  });
  return (
    <section className="frame h-[min(300px,40.5vh)] flex-none" aria-hidden="true">
      <div className="tabs">
        <div className="tab">タイムライン</div>
      </div>
      <div className="grid min-h-0 flex-1 grid-cols-[184px_minmax(0,1fr)] grid-rows-[28px_62fr_44fr_44fr_44fr_44fr]">
        {[-1, 0, 1, 2, 3, 4].map((row) => (
          <Fragment key={row}>
            <div className={`border-r border-b border-line ${row < 0 ? "bg-bar" : ""}`} />
            <div className={`relative border-b border-line ${row < 0 ? "bg-bar" : ""}`}>
              {row < 0 && Array.from({ length: 15 }, (_, i) => <i key={i} className="absolute top-0 h-full w-px bg-line" style={{ left: `${(i / 15) * 100}%` }} />)}
              {row >= 0 && cuts.filter((c) => row === 0 || c.cam === row).map((c) => <i key={c.left} className={`absolute top-1 bottom-1 ${row ? "rounded-[3px] bg-[#1e1e21]" : "bg-[#1a1a1d]"}`} style={{ left: c.left, width: c.width }} />)}
            </div>
          </Fragment>
        ))}
      </div>
    </section>
  );
}

/** 落とす所。押しても、フォルダを選べる */
function Drop({ tab, act, head, hint, rows, foot, pick }: { tab: string; act: boolean; head: string; hint: string; rows: Row[]; foot?: string; pick: () => void }) {
  return (
    <section className={`frame ${act ? "act" : ""}`} aria-label={tab}>
      <div className="tabs">
        <div className="tab">{tab}</div>
      </div>
      <button type="button" className="flex min-h-0 flex-1 flex-col items-center justify-center text-left hover:bg-hover" title="押すと、フォルダを選べます" onClick={pick}>
        <span className="block w-[376px]">
          <span className="block text-[20px] leading-7 font-semibold">{head}</span>
          <span className="mt-1 mb-5 block leading-5 text-sub">{hint}</span>
          <span className="block overflow-hidden rounded-[7px] bg-bar py-1">
            {rows.map(([icon, deep, name, note, kind, color]) => (
              <span key={name} className={`flex h-7 items-center gap-2 pr-3 ${kind === "drop" ? "chosen" : ""} ${kind ? "font-medium" : "text-sub"}`} style={{ paddingLeft: 12 + 24 * deep }}>
                <span className={`inline-flex ${color ?? "text-sub"}`}>
                  <Icon n={icon} />
                </span>
                {name}
                <span className="ml-auto text-[12px] font-normal text-sub">{note}</span>
              </span>
            ))}
          </span>
          {/* 左右の見出しの高さがそろうように、右にも同じ行を置く */}
          <span className="hint mt-3 block h-[18px]">{foot}</span>
        </span>
      </button>
    </section>
  );
}
