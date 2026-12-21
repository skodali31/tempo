// Keep comments, indentation and custom formatting when naming a snapshot.
const declaration = /^(\s*game\s+)"([^"]*)"/m;

export function variantName(source: string): string {
  return source.match(declaration)?.[2] ?? "";
}

export function namedRules(source: string, title: string): string {
  if (!title || /["\\\r\n]/.test(title)) {
    throw new Error("Enter a name without double quotes or backslashes.");
  }
  if (!declaration.test(source)) throw new Error('Add a game declaration such as game "Chess" first.');
  return source.replace(declaration, (_, prefix) => prefix + '"' + title + '"');
}

export type Entry = { name: string; source: string };

export function parseLibrary(raw: string | null): Entry[] {
  const entries = JSON.parse(raw ?? "[]");
  if (!Array.isArray(entries) || !entries.every(e => typeof e?.name === "string" && typeof e.source === "string")) {
    throw new Error("Invalid library");
  }
  return entries;
}
