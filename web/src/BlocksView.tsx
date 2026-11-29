// The beginner mode: build the rules file from blocks. Every block is one line of the
// file, and the file is rewritten from the blocks after each change, so the text below
// the blocks and the board both follow along.
import { useEffect, useRef } from "react";
import { Blockly, TOOLBOX, loadOutline, readOutline, theme } from "./blocks";
import { writeRules, type Item } from "./outline";
import type { Problem } from "./tempo";

interface Props {
  /** The outline to start from, read from the text when the view opens. */
  start: Item[];
  problems: Problem[];
  onChange(text: string): void;
}

export default function BlocksView({ start, problems, onChange }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const ws = useRef<Blockly.WorkspaceSvg | null>(null);
  // Which block wrote each line of the text, for pointing problems at blocks.
  const owners = useRef<(string | undefined)[]>([]);
  const changed = useRef(onChange);
  changed.current = onChange;

  useEffect(() => {
    const dark = matchMedia("(prefers-color-scheme: dark)");
    const workspace = Blockly.inject(box.current!, {
      toolbox: TOOLBOX,
      theme: theme(dark.matches),
      renderer: "zelos",
      trashcan: true,
      sounds: false,
      zoom: { controls: true, wheel: false, startScale: 0.8 },
      move: { scrollbars: true, drag: true, wheel: true },
    });
    ws.current = workspace;
    Blockly.Events.disable();
    loadOutline(workspace, start);
    Blockly.Events.enable();
    owners.current = writeRules(start).owners;

    workspace.addChangeListener((e: Blockly.Events.Abstract) => {
      if (e.isUiEvent || workspace.isDragging()) return;
      const { items, loose } = readOutline(workspace);
      for (const b of workspace.getAllBlocks(false)) b.setWarningText(null, "loose");
      for (const b of loose) b.setWarningText("Moves only count inside a piece.", "loose");
      const written = writeRules(items);
      owners.current = written.owners;
      changed.current(written.text);
    });

    const retheme = () => workspace.setTheme(theme(dark.matches));
    dark.addEventListener("change", retheme);
    const resize = new ResizeObserver(() => Blockly.svgResize(workspace));
    resize.observe(box.current!);
    return () => {
      dark.removeEventListener("change", retheme);
      resize.disconnect();
      workspace.dispose();
      ws.current = null;
    };
    // The outline is only read when the view opens; after that the blocks lead.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Show each problem on the block that wrote its line.
  useEffect(() => {
    const workspace = ws.current;
    if (!workspace) return;
    const byBlock = new Map<string, string[]>();
    for (const p of problems) {
      const id = owners.current[p.line - 1];
      if (id) byBlock.set(id, [...(byBlock.get(id) ?? []), p.message + (p.help ? ` (${p.help})` : "")]);
    }
    for (const b of workspace.getAllBlocks(false)) {
      const messages = byBlock.get(b.id);
      b.setWarningText(messages ? messages.join("\n") : null, "problem");
    }
  }, [problems]);

  return <div className="blocks" ref={box} />;
}
