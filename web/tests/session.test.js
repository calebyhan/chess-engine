// The session with a stand-in for the engine.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Session, lineText } from "../src/core/session.js";
import { parseLine } from "../src/core/uci.js";

class FakeEngine {
  searches = [];
  isSupported = () => true;
  load = async (onProgress) => onProgress(5);
  stop() {
    this.current = null;
  }
  search(request) {
    this.searches.push(request);
    return new Promise((resolve, reject) => (this.current = { ...request, resolve, reject }));
  }
}
const settle = () => new Promise((resolve) => setTimeout(resolve, 5));

async function start() {
  const engine = new FakeEngine();
  const session = new Session(engine, { reply: 0, analysis: 0 });
  await session.start();
  const answer = async (move) => {
    engine.current.resolve({ type: "bestmove", move });
    await settle();
  };
  return { engine, session, answer };
}

test("a game: the engine replies, moves are taken back, and the person resigns", async () => {
  const { engine, session, answer } = await start();
  assert.equal(session.state.engine, "ready");
  assert.equal(session.state.canTakeBack, false);
  assert.deepEqual(session.movesFrom("e2").map((m) => m.to), ["e3", "e4"]);
  assert.equal(session.move("e5"), false);
  assert.equal(session.move("e4"), true);
  assert.equal(session.state.thinking, true);
  assert.equal(session.move("e5"), false, "not the person's turn");
  assert.deepEqual(engine.current.moves, ["e2e4"]);
  await answer("e7e5");
  assert.equal(session.state.thinking, false);
  assert.deepEqual(session.state.moves.map((m) => m.san), ["e4", "e5"]);
  session.goTo(1);
  assert.equal(session.state.canMove, false);
  session.takeBack();
  assert.equal(session.state.moves.length, 0);
  session.move("d4");
  session.resign();
  assert.deepEqual(session.state.result, { winner: "b", reason: "Resignation" });
  assert.equal(engine.current, null);
  session.newGame({ player: "b", level: 5 });
  assert.equal(session.state.thinking, true);
  assert.equal(engine.current.level.milliseconds, 2000);
  assert.equal(session.state.canTakeBack, false);
});

test("late answers are ignored and problems are shown", async () => {
  const { engine, session } = await start();
  session.move("e4");
  const late = engine.current;
  session.takeBack();
  late.resolve({ move: "e7e5" });
  await settle();
  assert.equal(session.state.moves.length, 0);
  session.move("e4");
  const { error } = console;
  console.error = () => {};
  engine.current.reject(new Error("gone"));
  await settle();
  console.error = error;
  assert.equal(session.state.error, "gone");
  assert.equal(session.state.thinking, false);
  session.takeBack();
  assert.equal(session.state.error, null);
});

test("analysis is for White and follows the board", async () => {
  const { engine, session } = await start();
  session.load("1. e4 e5 2. Nf3");
  assert.equal(session.state.mode, "analyse");
  session.goTo(1);
  await settle();
  engine.current.onInfo(parseLine("info depth 9 seldepth 9 score cp -30 nodes 10 nps 9 hashfull 0 time 1 pv e7e5 g1f3 b8c6"));
  const { analysis } = session.state;
  assert.equal(analysis.scoreText, "+0.30");
  assert.equal(lineText(analysis.line), "1… e5 2. Nf3 Nc6");
  const { current } = engine;
  session.setAnalysing(false);
  current.onInfo(parseLine("info depth 10 score cp 1 nodes 1 nps 1 pv e7e5"));
  await settle();
  assert.equal(session.state.analysis, null);
  assert.equal(engine.current, null);
  assert.equal(session.move("c5"), true, "both sides can be moved");
  session.setMode("play");
  assert.equal(session.state.player, "w");
  assert.throws(() => session.load("nonsense"));
  assert.equal(session.state.moves.length, 2);
});

test("the state is a new object for every change, and only then", async () => {
  const { session } = await start();
  const seen = [];
  const stop = session.subscribe((state) => seen.push(state));
  const before = session.state;
  assert.equal(session.state, before);
  session.move("e4");
  assert.notEqual(session.state, before);
  assert.equal(before.moves.length, 0);
  assert.equal(seen.at(-1), session.state);
  stop();
  session.takeBack();
  assert.notEqual(seen.at(-1), session.state);
});

test("an engine that does not load", async () => {
  const old = new FakeEngine();
  old.isSupported = () => false;
  const session = new Session(old);
  await session.start();
  assert.equal(session.state.engine, "unsupported");
});
