// The computer opponent's thinking, off the page's main thread so the page never
// freezes while it searches. Each request carries the rules and the moves so far; the
// worker builds its own copy of the game and answers with a move name, or null.
import init, { Game } from "./wasm/tempo_web.js";
import type { Request, Reply } from "./engine";

const ready = init();

self.onmessage = async (e: MessageEvent<Request>) => {
  await ready;
  const { id, source, history, depth, nodes, noise } = e.data;
  let move: string | null = null;
  try {
    const game = new Game(source);
    for (const m of history) game.play(m);
    move = game.bestMove(depth, nodes, noise, Math.floor(Math.random() * 2 ** 32)) ?? null;
    game.free();
  } catch {
    // Rules that don't compile can't be played; the page only asks with good rules.
  }
  const reply: Reply = { id, move };
  self.postMessage(reply);
};
