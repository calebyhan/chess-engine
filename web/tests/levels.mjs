// Lets neighbouring levels play each other: node tests/levels.mjs [games]
import { readFile } from "node:fs/promises";
import { Chess } from "chess.js";
import { ending } from "../src/core/game.js";
import { LEVELS } from "../src/core/levels.js";
import { startEngine } from "../src/core/wasm.js";

const games = Number(process.argv[2] ?? 20);
const module = await WebAssembly.compile(await readFile(new URL("../src/core/engine.wasm", import.meta.url)));

async function match(strong, weak) {
  let answer;
  const engine = await startEngine(module, (line) => (answer = line));
  let points = 0;
  let plies = 0;
  for (let i = 0; i < games; i++) {
    const chess = new Chess();
    engine.newGame();
    // Four random plies, so that the strong levels do not repeat one game.
    for (let j = 0; j < 4; j++) {
      const moves = chess.moves();
      chess.move(moves[Math.floor(Math.random() * moves.length)]);
    }
    const start = chess.fen();
    const played = [];
    const color = i % 2 ? "b" : "w";
    while (!ending(chess) && played.length < 300) {
      const level = chess.turn() === color ? strong : weak;
      engine.setPosition(start, played);
      if (level.nodes) engine.goWeak(level);
      else engine.go(level.milliseconds);
      played.push(chess.move(answer.split(" ")[1]).lan);
    }
    const winner = ending(chess)?.winner;
    points += winner ? Number(winner === color) : 0.5;
    plies += played.length;
  }
  console.log(`${strong.name} against ${weak.name}: ${points} of ${games}, ${Math.round(plies / games)} plies a game`);
}

const only = process.argv[3];
await Promise.all(
  LEVELS.slice(1, 5).map((strong, i) => (only && Number(only) !== i ? undefined : match(strong, LEVELS[i]))),
);
