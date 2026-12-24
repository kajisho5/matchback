// アイコン。16の升目に、太さ1.4の丸い端の線で描く（oncemoreと同じ描き方）
const P = {
  video: '<rect x="1.6" y="4" width="8.8" height="8" rx="1.6"/><path d="M10.6 7.2l3.8-2.1v5.8l-3.8-2.1"/>',
  switcher: '<rect x="1.6" y="3.4" width="12.8" height="9.2" rx="1.6"/><path d="M4.4 9.8h1M7.5 9.8h1M10.6 9.8h1"/><path d="M4.4 6.4h7.2"/>',
  play: '<path d="M4.6 3.1a.7.7 0 0 1 1.05-.6l8 4.9a.7.7 0 0 1 0 1.2l-8 4.9a.7.7 0 0 1-1.05-.6z" fill="currentColor" stroke="none"/>',
  pause: '<path d="M5 3v10M11 3v10" stroke-width="2.6"/>',
  back: '<path d="M12.4 3.6v8.8L5.8 8z" fill="currentColor" stroke="none"/><path d="M3.8 3.6v8.8"/>',
  fwd: '<path d="M3.6 3.6v8.8L10.2 8z" fill="currentColor" stroke="none"/><path d="M12.2 3.6v8.8"/>',
  left: '<path d="M10 4L6 8l4 4"/>',
  right: '<path d="M6 4l4 4-4 4"/>',
  left2: '<path d="M8 4L4 8l4 4M12.4 4l-4 4 4 4"/>',
  right2: '<path d="M8 4l4 4-4 4M3.6 4l4 4-4 4"/>',
  down: '<path d="M4 6l4 4 4-4"/>',
  wipe: '<rect x="1.8" y="2.8" width="12.4" height="10.4" rx="1.6"/><path d="M8 1v14"/><path d="M8.4 3.2h4.2c.6 0 1.1.5 1.1 1.1v7.4c0 .6-.5 1.1-1.1 1.1H8.4z" fill="currentColor" stroke="none" opacity=".5"/>',
  cutb: '<path d="M3.4 2.6v10.8"/><path d="M12.8 4v8L7 8z" fill="currentColor" stroke="none"/><path d="M5.4 2.6v3M5.4 10.4v3" stroke-width="1"/>',
  cutf: '<path d="M12.6 2.6v10.8"/><path d="M3.2 4v8L9 8z" fill="currentColor" stroke="none"/><path d="M10.6 2.6v3M10.6 10.4v3" stroke-width="1"/>',
  add: '<path d="M8 2v7.6M4.9 6.7L8 9.8l3.1-3.1M2.3 11v1.4A1.3 1.3 0 0 0 3.6 13.7h8.8a1.3 1.3 0 0 0 1.3-1.3V11"/>',
  trash: '<path d="M2.8 4.4h10.4M6 4.2V2.6h4v1.6M4.2 4.6l.6 8.8h6.4l.6-8.8M6.8 7.2v3.6M9.2 7.2v3.6"/>',
  out: '<circle cx="7" cy="7" r="4.5"/><path d="M10.3 10.3l3.4 3.4M5.2 7h3.6"/>',
  zin: '<circle cx="7" cy="7" r="4.5"/><path d="M10.3 10.3l3.4 3.4M5.2 7h3.6M7 5.2v3.6"/>',
  warn: '<path d="M8 2.4l6.2 10.8H1.8z"/><path d="M8 6.6v3.2M8 11.6v.1"/>',
  ok: '<path d="M3 8.6l3.2 3.2L13 4.8"/>',
  folder: '<path d="M1.8 4.4c0-.7.6-1.2 1.2-1.2h3.2l1.6 1.8H13c.7 0 1.2.5 1.2 1.2v5.4c0 .7-.5 1.2-1.2 1.2H3c-.6 0-1.2-.5-1.2-1.2z"/>',
  doc: '<path d="M4 1.8h5.2l3.2 3.2v8c0 .7-.5 1.2-1.2 1.2H4c-.7 0-1.2-.5-1.2-1.2V3c0-.7.5-1.2 1.2-1.2z"/><path d="M9 2v3.2h3.2"/>',
} as const;

export type IconName = keyof typeof P;

export function Icon({ n, s = 16 }: { n: IconName; s?: number }) {
  return <svg viewBox="0 0 16 16" width={s} height={s} fill="none" stroke="currentColor" strokeWidth={1.4} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" dangerouslySetInnerHTML={{ __html: P[n] }} />;
}

/** 絵だけのボタン。why は、押せないときの理由 */
export function IconButton({ n, label, why, s = 14, on, className = "", ...rest }: { n: IconName; label: string; why?: string; s?: number; on?: boolean } & React.ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button type="button" className={`ic ${on ? "on" : ""} ${className}`} title={rest.disabled && why ? why : label} aria-label={label} aria-pressed={on} {...rest}>
      <Icon n={n} s={s} />
    </button>
  );
}
