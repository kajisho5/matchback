import type { APIRoute } from "astro";

export const GET: APIRoute = ({ site }) => {
  const at = { ja: new URL("/matchback/", site).href, en: new URL("/matchback/en/", site).href };
  const pair = Object.entries(at).map(([lang, href]) => `<xhtml:link rel="alternate" hreflang="${lang}" href="${href}"/>`).join("");
  const pages = Object.values(at).map((href) => `<url><loc>${href}</loc>${pair}</url>`).join("");
  return new Response(`<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">${pages}</urlset>`, { headers: { "Content-Type": "application/xml" } });
};
