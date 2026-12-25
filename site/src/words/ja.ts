import type { Words } from "./index";

export const ja: Words = {
  title: "matchback：スイッチングを残して、カメラの元素材に差し替える",
  description:
    "ISO収録かPGM収録と、カメラの元素材を読み込むと、カットは本番のまま、映像を元素材に差し替えたマルチカムのタイムラインができます。DaVinci ResolveとPremiere Proに対応。MacとWindowsで使える無料のアプリです。",
  headline: [
    ["スイッチングは、", "そのまま。"],
    ["映像だけ、", "カメラの元素材に。"],
  ],
  lead: "スイッチャーの収録とカメラの元素材を読み込むと、カットもアングルも本番どおりのまま、映像を元素材に差し替えたマルチカムのタイムラインができます。",
  iso: "ISO収録",
  original: "カメラの元素材",
  compare: "ISO収録と元素材の境目",
  mac: "Mac用をダウンロード",
  windows: "Windows用をダウンロード",
  systems: "無料。macOS 13以降、Windows 10と11。",
  pick: "GitHubのページが開いたら、Macは .dmg、Windowsは .exe で終わるファイルを選びます。",
  steps: [
    {
      title: "収録と元素材を、ドロップする",
      text: "ISO収録のフォルダと、全カメラ分の元素材。ISO収録が無ければ、PGM収録のファイルだけでも使えます。ファイル名はそのままで、カメラは自動で判別します。",
      alt: "matchbackの最初の画面。左にスイッチャーの収録、右にカメラの元素材をドロップする",
    },
    {
      title: "あとは、同期を待つだけ",
      text: "音声で大まかな位置を決め、映像で1フレームまで合わせます。同期したカメラから、元素材に差し替わります。",
      alt: "全カメラの同期が終わった画面。モニターの左半分がPGM、右半分がカメラの元素材で、1枚の映像としてつながっている",
    },
    {
      title: "ボタン1つで、DaVinci Resolveへ",
      text: "編集できるマルチカムのタイムラインが、そのまま入ります。音声は、PGMのままです。",
      alt: "DaVinci Resolveのエディットページ。23カットのマルチカムと、PGMの音声が並んでいる",
    },
  ],
  questions: [
    { q: "無料のDaVinci Resolveでも使える？", a: "使えます。ボタンで直接送れるのはDaVinci Resolve Studioだけなので、書き出したファイルをDaVinciの「読み込み」から開きます。" },
    { q: "Premiere Proは？", a: "Premiere用に書き出したファイルを読み込みます。マルチカムのシーケンスと、カメラ別にトラックを分けたシーケンスの2つが入っています。" },
    { q: "TCがそろっていない素材は？", a: "同期できます。自動で同期できなかった素材は「要確認」と表示するので、手動で合わせられます。" },
    { q: "元のファイルは変わらない？", a: "読み取るだけです。素材のフォルダに何も書かず、外へ送ることもありません。" },
    { q: "対応しているスイッチャーは？", a: "ISO収録は、ATEMのうち収録フォルダに .drp ができる機種（ATEM Mini Extreme ISO G2 など）です。PGM収録だけで使うときは、機種を問いません。" },
    { q: "ISO収録が無いときは？", a: "PGM収録のファイルから、カットの位置とカメラを検出します。ディゾルブやPinP、テロップの重なった所は、PGMの映像のまま残ります。" },
    { q: "Windowsで「PCが保護されました」と出る", a: "「詳細情報」から「実行」を押してください。" },
    {
      q: "どこまで確かめてある？",
      a: "正解の分かっている架空の本番で、ずれが1フレーム以内に収まることを確かめています。実際のスイッチャーの収録、MacからDaVinciへの送信、Premiere Proと無料のDaVinci Resolveでの読み込みは、まだ確かめていません。",
      link: { text: "検証の状況", href: "https://github.com/kajisho5/matchback#検証の状況" },
    },
  ],
  report: "不具合を報告",
  other: "English",
  notice:
    "ATEM、DaVinci Resolve は Blackmagic Design の、Premiere Pro は Adobe の製品です。matchback は、これらの会社とは関係のない個人の制作物です。画面と映像は、テスト用に作った架空の演奏会です。",
  missing: { title: "ページが見つかりません", back: "matchbackのページへ" },
};
