import { useState } from "react";

type Props = {
  /** ふだん出しておく文字 */
  show: string;
  /** 打ち込み始めるときの中身 */
  value: string;
  width: number;
  label: string;
  /** 何を書けばよいか */
  hint: string;
  /** 打ち込まれた物を受け取る。読めなければ false を返す */
  put: (text: string) => boolean;
  className?: string;
};

/** ふだんは文字。押すと、打ち込める欄に替わる */
export function Typed({ show, value, width, label, hint, put, className = "" }: Props) {
  const [text, setText] = useState<string | null>(null);
  const [wrong, setWrong] = useState(false);
  if (text === null)
    return (
      <button type="button" className={`tap h-5 flex-none px-1 ${className}`} style={{ minWidth: width }} aria-label={`${label} ${show}`} title={`押すと、${hint}`} onClick={() => (setText(value), setWrong(false))}>
        {show}
      </button>
    );
  return (
    <input
      autoFocus
      className={`h-5 flex-none rounded-[5px] border bg-field px-[3px] ${wrong ? "border-warn" : "border-field-line"} ${className}`}
      style={{ width }}
      aria-label={label}
      aria-invalid={wrong}
      title={`${hint}。Enterで決まります`}
      spellCheck={false}
      value={text}
      onFocus={(e) => e.target.select()}
      onChange={(e) => (setText(e.target.value), setWrong(false))}
      onBlur={() => setText(null)}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.nativeEvent.isComposing) return;
        if (e.key === "Escape") setText(null);
        if (e.key === "Enter") put(text) ? setText(null) : setWrong(true);
      }}
    />
  );
}
