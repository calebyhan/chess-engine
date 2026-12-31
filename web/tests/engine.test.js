// The compiled engine, without a browser. Run `npm run engine` first.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { LEVELS } from "../src/core/levels.js";
import { startEngine } from "../src/core/wasm.js";

const module = await WebAssembly.compile(await readFile(new URL("../src/core/engine.wasm", import.meta.url)));
const START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

async function start() {
  const lines = [];
  return { lines, engine: await startEngine(module, (line) => lines.push(line)) };
}

test("searches exactly like the normal build", async () => {
  const { engine, lines } = await start();
  engine.bench();
  assert.match(lines[0], /^bench 466763 nodes/);
});

test("every level finds a mate in one", async () => {
  const { engine, lines } = await start();
  for (const level of LEVELS) {
    assert.ok(engine.setPosition(START, ["f2f3", "e7e5", "g2g4"]));
    if (level.nodes) engine.goWeak(level);
    else engine.go(level.milliseconds);
    assert.equal(lines.at(-1), "bestmove d8h4", level.name);
  }
});

test("positions without a move, and bad ones", async () => {
  const { engine, lines } = await start();
  assert.ok(engine.setPosition("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", []));
  engine.goWeak(LEVELS[0]);
  engine.go(10);
  assert.deepEqual(lines, ["bestmove 0000", "bestmove 0000"]);
  assert.equal(engine.setPosition("nonsense", []), false);
  assert.match(lines.at(-1), /^error /);
  assert.equal(engine.setPosition(START, ["e2e5"]), false);
  assert.match(lines.at(-1), /illegal move 'e2e5'/);
});
