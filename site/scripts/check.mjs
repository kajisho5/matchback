// できあがったページの点検。1つでも間違っていたら、公開しない
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

const dist = new URL("../dist/", import.meta.url).pathname;
const base = "/matchback/";
const site = "https://kajisho5.github.io";
const wrong = [];
const fail = (page, what) => wrong.push(`${page}: ${what}`);
const files = readdirSync(dist, { recursive: true }).map(String).filter((f) => statSync(join(dist, f)).isFile());
const pages = files.filter((f) => f.endsWith(".html"));
const chars = new Set(readFileSync(join(dist, "fonts/chars.txt"), "utf8"));

const here = (url) => {
  const path = decodeURI(url.split("#")[0]);
  if (!path.startsWith(base)) return false;
  const file = join(dist, path.slice(base.length));
  return existsSync(path.endsWith("/") ? join(file, "index.html") : file);
};

for (const page of pages) {
  const html = readFileSync(join(dist, page), "utf8");
  const lang = page.startsWith("en/") ? "en" : "ja";
  if (!html.includes(`<html lang="${lang}"`)) fail(page, `言語が ${lang} になっていない`);
  if (!/<title>[^<]+<\/title>/.test(html) || !/<meta name="description" content="[^"]+"/.test(html)) fail(page, "題名か説明が無い");
  if ((html.match(/<h1[\s>]/g) ?? []).length !== 1) fail(page, "h1 が1つではない");
  for (const [tag] of html.matchAll(/<img\b[^>]*>/g)) if (!/\salt(=|\s|>)/.test(tag)) fail(page, `画像の説明が無い ${tag.slice(0, 80)}`);
  const urls = [...html.matchAll(/\s(?:href|src)="([^"]+)"/g)].map((m) => m[1]);
  for (const [, set] of html.matchAll(/\ssrcset="([^"]+)"/g)) urls.push(...set.split(",").map((s) => s.trim().split(/\s+/)[0]));
  for (const url of urls) {
    if (/^(#|data:)/.test(url)) continue;
    if (url.startsWith(site + base) ? !here(url.slice(site.length)) : url.startsWith("/") ? !here(url) : !url.startsWith("https://")) fail(page, `つながらないリンク ${url}`);
  }
  const text = html.replace(/<(script|style)\b[\s\S]*?<\/\1>/g, "").replace(/<[^>]+>/g, "").replace(/&#(\d+);/g, (_, n) => String.fromCodePoint(n)).replace(/&[a-z]+;/g, "").replace(/\s/g, "");
  const none = [...new Set(text)].filter((c) => !chars.has(c));
  if (none.length) fail(page, `書体に入っていない文字 ${none.join("")}（scripts/fonts.sh を動かす）`);
  if (page === "404.html") continue;
  for (const l of ["ja", "en", "x-default"]) if (!html.includes(`hreflang="${l}" href="${site}`)) fail(page, `${l} のページの案内が無い`);
  if (!html.includes(`rel="canonical" href="${site}${base}${lang === "en" ? "en/" : ""}"`)) fail(page, "正規アドレスが違う");
  if (!html.includes(`og:image" content="${site}${base}share-${lang}.png"`) || !existsSync(join(dist, `share-${lang}.png`))) fail(page, "共有用の画像が無い");
}
for (const need of ["index.html", "en/index.html", "404.html", "sitemap.xml", "apple-touch-icon.png"]) if (!files.includes(need)) fail(need, "できていない");

if (wrong.length) {
  console.error(wrong.join("\n"));
  process.exit(1);
}
console.log(`点検に合格（${pages.length}ページ）`);
