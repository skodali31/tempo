import { useRef, useState } from "react";
import { compile, stateOf } from "./tempo";

import { type Entry, namedRules, parseLibrary, variantName } from "./rulesFile";

const KEY = "tempo.library.v1";

function readLibrary(): Entry[] {
  return parseLibrary(localStorage.getItem(KEY));
}

function gameName(source: string) {
  const result = compile(source);
  if (!result.ok) throw new Error(result.problems[0]?.message ?? "Invalid rules");
  try {
    return stateOf(result.game).name;
  } finally {
    result.game.free();
  }
}

function download({ name, source }: Entry) {
  const link = document.createElement("a");
  link.download = name.replace(/[^\p{L}\p{N}._ -]/gu, "_") + ".tempo";
  link.href = URL.createObjectURL(new Blob([source], { type: "text/plain;charset=utf-8" }));
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}

interface Props {
  source: string;
  onRename: (source: string) => void;
  onOpen: (source: string) => void;
  notify: (message: string) => void;
}

export function Library({ source, onRename, onOpen, notify }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const [entries, setEntries] = useState<Entry[]>([]);
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  function show() {
    setError("");
    try {
      setEntries(readLibrary());
    } catch {
      setError("Local library unavailable. You can still export a file.");
    }
    setName(variantName(source));
    dialog.current!.showModal();
  }

  function store(entry: Entry, remove = false) {
    try {
      const current = readLibrary();
      const rest = current.filter(e => e.name !== entry.name);
      if ((remove || rest.length !== current.length) &&
        !confirm(`${remove ? "Delete" : "Replace"} “${entry.name}” in this browser?`)) return false;
      const next = remove ? rest : [entry, ...rest];
      localStorage.setItem(KEY, JSON.stringify(next));
      setEntries(next);
      setError("");
      return true;
    } catch {
      setError("Could not update local storage. Export a file to keep a copy.");
      return false;
    }
  }

  function save(exportOnly: boolean) {
    const title = name.trim();
    let renamed: string;
    try {
      renamed = namedRules(source, title);
      if (gameName(renamed) !== title) throw new Error("Check the game name.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Fix any rule errors before saving.");
      return;
    }
    const entry = { name: title, source: renamed };
    if (exportOnly) {
      setError("");
      return download(entry);
    }
    if (!store(entry)) return;
    onRename(renamed);
    dialog.current!.close();
    notify(`Saved “${title}” in this browser.`);
  }

  function open(entry: Entry) {
    if (!confirm(`Open “${entry.name}”? This replaces the current draft and starts a new game.`)) return;
    onOpen(entry.source);
    dialog.current!.close();
  }

  async function importFile(file: File) {
    setBusy(true);
    setError("");
    try {
      if (file.size > 1024 * 1024) throw new Error("Choose a rules file under 1 MiB.");
      const text = (await file.text()).replace(/\r\n?/g, "\n");
      const title = gameName(text);
      if (dialog.current?.open) open({ name: title, source: text });
    } catch (e) {
      setError("Import failed. " + (e instanceof Error ? e.message : "Check the rules file."));
    } finally {
      setBusy(false);
    }
  }

  return <>
    <button className="btn library-toggle" onClick={show}>My rules</button>
    <dialog ref={dialog} className="library" aria-labelledby="library-title">
      <div className="library-row">
        <h2 id="library-title">My rules</h2>
        <button className="btn" onClick={() => dialog.current?.close()}>Close</button>
      </div>
      <form onSubmit={e => { e.preventDefault(); save(false); }}>
        <label>Variant name
          <input value={name} onChange={e => setName(e.target.value)} maxLength={120} />
        </label>
        <div className="library-row">
          <button className="btn prominent">Save rules</button>
          <button type="button" className="btn" onClick={() => save(true)}>Export .tempo</button>
          <button type="button" className="btn" disabled={busy} onClick={() => input.current?.click()}>Import file</button>
          <input hidden type="file" ref={input} accept=".tempo,.txt" onChange={e => {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (file) void importFile(file);
          }} />
        </div>
      </form>
      {error && <p role="alert">{error}</p>}
      <h3>Saved in this browser</h3>
      {!entries.length && <p>Save a set of rules here or export a file to use on another device.</p>}
      {entries.map(entry => <div className="library-row saved" key={entry.name}>
        <strong>{entry.name}</strong>
        <button className="btn" onClick={() => open(entry)}>Open</button>
        <button className="btn" onClick={() => download(entry)}>Export</button>
        <button className="btn" onClick={() => store(entry, true)}>Delete</button>
      </div>)}
    </dialog>
  </>;
}
