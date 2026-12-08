// Share links: a variant's rules, packed into the part of the link after "#".
//
// The text is compressed (deflate) and written in URL-safe base64, so a whole game of
// chess fits in a few hundred characters. Nothing is sent to a server: the part after
// "#" never leaves the browser, and the page unpacks it when it opens.

const PREFIX = "rules=";

async function pipe(bytes: Uint8Array, through: CompressionStream | DecompressionStream): Promise<Uint8Array> {
  const stream = new Blob([bytes as BlobPart]).stream().pipeThrough(through);
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

function toBase64Url(bytes: Uint8Array): string {
  let binary = "";
  for (const b of bytes) binary += String.fromCharCode(b);
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function fromBase64Url(text: string): Uint8Array {
  const binary = atob(text.replace(/-/g, "+").replace(/_/g, "/"));
  return Uint8Array.from(binary, (c) => c.charCodeAt(0));
}

/** The part after "#" that carries these rules. */
export async function packRules(source: string): Promise<string> {
  const packed = await pipe(new TextEncoder().encode(source), new CompressionStream("deflate-raw"));
  return PREFIX + toBase64Url(packed);
}

/**
 * The rules in a link's "#" part (with or without the "#"), or null when there are none.
 * Throws when the part says it holds rules but they can't be read, say because the link
 * was cut short when it was copied.
 */
export async function unpackRules(hash: string): Promise<string | null> {
  const part = hash.replace(/^#/, "");
  if (!part.startsWith(PREFIX)) return null;
  const bytes = await pipe(fromBase64Url(part.slice(PREFIX.length)), new DecompressionStream("deflate-raw"));
  return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
}

/** A link to this page that opens with these rules. */
export async function shareLink(source: string, page: string): Promise<string> {
  return `${page.split("#")[0]}#${await packRules(source)}`;
}
