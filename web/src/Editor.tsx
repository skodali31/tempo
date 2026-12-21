// A plain text editor for rules files: a textarea over a copy of the text that marks
// the problems, with line numbers beside it.
import { forwardRef, useImperativeHandle, useRef, type ReactNode } from "react";
import type { Problem } from "./tempo";

export interface EditorHandle {
  /** Moves the cursor to a line and column (1-based) and scrolls it into view. */
  goTo(line: number, col: number): void;
}

interface Props {
  value: string;
  problems: Problem[];
  onChange(value: string): void;
  /** For showing the text the builder writes. */
  readOnly?: boolean;
  /** A shorter editor, under the builder. */
  short?: boolean;
}

/** Character offset of a 1-based line and column. */
function offset(lines: string[], line: number, col: number): number {
  let at = 0;
  for (let i = 0; i < line - 1 && i < lines.length; i++) at += lines[i].length + 1;
  return at + col - 1;
}

/** The text with each problem's range wrapped in a <mark>. */
function marked(text: string, problems: Problem[]): ReactNode[] {
  const lines = text.split("\n");
  const ranges = problems
    .map((p) => {
      const start = offset(lines, p.line, p.col);
      const end = Math.max(offset(lines, p.endLine, p.endCol), start + 1);
      return [start, end] as const;
    })
    .sort((a, b) => a[0] - b[0]);
  if (!ranges.length) {
    return text.split(/(#[^\n]*|"[^"\n]*"|\b(?:game|board|piece|step|leap|slide|win|promote|setup|rule|capture|castle|by)\b)/g)
      .map((token, i) => i % 2 ? <span key={i} className={token.startsWith("#") ? "comment" : token.startsWith('"') ? "string" : "keyword"}>{token}</span> : token);
  }
  const out: ReactNode[] = [];
  let at = 0;
  ranges.forEach(([start, end], i) => {
    if (start < at) return;
    out.push(text.slice(at, start));
    // An error at the end of a line or file still needs something to underline.
    const inside = text.slice(start, end).replace(/\n/g, " \n") || " ";
    out.push(<mark key={i}>{inside}</mark>);
    at = end;
  });
  out.push(text.slice(at));
  // A trailing newline needs a character after it to take up a line.
  out.push("\n");
  return out;
}

export const Editor = forwardRef<EditorHandle, Props>(function Editor(
  { value, problems, onChange, readOnly = false, short = false },
  ref,
) {
  const area = useRef<HTMLTextAreaElement>(null);
  const shadow = useRef<HTMLPreElement>(null);
  const gutter = useRef<HTMLDivElement>(null);

  useImperativeHandle(ref, () => ({
    goTo(line, col) {
      const el = area.current;
      if (!el) return;
      const at = offset(value.split("\n"), line, col);
      el.focus();
      el.setSelectionRange(at, at);
      const lineHeight = parseFloat(getComputedStyle(el).lineHeight);
      el.scrollTop = Math.max(0, (line - 4) * lineHeight);
    },
  }));

  const syncScroll = () => {
    const el = area.current;
    if (!el) return;
    if (shadow.current) {
      shadow.current.scrollTop = el.scrollTop;
      shadow.current.scrollLeft = el.scrollLeft;
    }
    if (gutter.current) gutter.current.scrollTop = el.scrollTop;
  };

  const bad = new Set(problems.map((p) => p.line));
  const count = value.split("\n").length;

  return (
    <div className={`editor${short ? " short" : ""}`}>
      <div className="gutter" ref={gutter} aria-hidden>
        {Array.from({ length: count }, (_, i) => (
          <div key={i} className={bad.has(i + 1) ? "bad" : undefined}>
            {i + 1}
          </div>
        ))}
      </div>
      <div className={problems.length ? "code" : "code colored"}>
        <pre className="shadow" ref={shadow} aria-hidden>
          {marked(value, problems)}
        </pre>
        <textarea
          ref={area}
          value={value}
          spellCheck={false}
          autoCapitalize="off"
          autoComplete="off"
          aria-label={readOnly ? "Rules file written by the builder" : "Rules file"}
          readOnly={readOnly}
          onChange={(e) => onChange(e.target.value)}
          onScroll={syncScroll}
          onKeyDown={(e) => {
            // Tab inserts two spaces instead of leaving the editor.
            if (readOnly || e.key !== "Tab" || e.shiftKey) return;
            e.preventDefault();
            const el = e.currentTarget;
            const { selectionStart: s, selectionEnd: t } = el;
            onChange(value.slice(0, s) + "  " + value.slice(t));
            requestAnimationFrame(() => el.setSelectionRange(s + 2, s + 2));
          }}
        />
      </div>
    </div>
  );
});
