// Asks the computer opponent for a move. The search runs in a Web Worker
// (engine.worker.ts), so this returns a promise.

export interface Request {
  id: number;
  source: string;
  /** Moves played so far, by name. */
  history: string[];
  depth: number;
  nodes: number;
  /** How far each move's score may be nudged at random, in hundredths of a pawn. */
  noise: number;
}

export interface Reply {
  id: number;
  move: string | null;
}

/** How hard the computer tries: moves it looks ahead, the most positions it checks, and how much randomness it adds. */
export const LEVELS = [
  { name: "Adagio", difficulty: "Easy", depth: 1, nodes: 2_000, noise: 80 },
  { name: "Andante", difficulty: "Medium", depth: 2, nodes: 20_000, noise: 25 },
  { name: "Allegro", difficulty: "Hard", depth: 3, nodes: 100_000, noise: 0 },
  { name: "Presto", difficulty: "Hardest", depth: 4, nodes: 400_000, noise: 0 },
];

let worker: Worker | null = null;
let nextId = 0;
const waiting = new Map<number, (move: string | null) => void>();

function engine(): Worker {
  if (!worker) {
    worker = new Worker(new URL("./engine.worker.ts", import.meta.url), { type: "module" });
    worker.onmessage = (e: MessageEvent<Reply>) => {
      waiting.get(e.data.id)?.(e.data.move);
      waiting.delete(e.data.id);
    };
  }
  return worker;
}

/** The computer's move for this game at this level, or null if it has none. */
export function think(source: string, history: string[], level: number): Promise<string | null> {
  const id = nextId++;
  const { depth, nodes, noise } = LEVELS[level];
  const request: Request = { id, source, history, depth, nodes, noise };
  return new Promise((resolve) => {
    waiting.set(id, resolve);
    engine().postMessage(request);
  });
}
