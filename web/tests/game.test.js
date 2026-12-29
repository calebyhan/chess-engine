import assert from "node:assert/strict";
import { test } from "node:test";
import { GameLine, ending } from "../src/core/game.js";
import { formatScore, forWhite, parseLine, whiteShare } from "../src/core/uci.js";

const play = (...moves) => {
  const game = new GameLine();
  for (const move of moves) assert.ok(game.play(move), move);
  return game;
};

test("moves can be played, looked back at and replaced", () => {
  const game = play("e4", "e7e5", "Nf3");
  assert.equal(game.play("Ke7"), true);
  assert.equal(game.play("Ke7"), false);
  game.goTo(1);
  assert.equal(game.play("e5"), true);
  assert.equal(game.moves.length, 4, "the same move keeps what follows");
  game.goTo(1);
  game.play("c5");
  assert.deepEqual(game.moves.map((m) => m.san), ["e4", "c5"]);
  game.takeBack(1);
  assert.equal(game.ply, 1);
});

test("castling, en passant and promotion have the engine's notation", () => {
  const game = new GameLine();
  game.load("4k2r/P7/8/4Pp2/8/8/8/4K2R w Kk f6 0 1");
  const lan = (move) => {
    assert.ok(game.play(move), move);
    const played = game.moves.at(-1).lan;
    game.takeBack(1);
    return played;
  };
  assert.equal(lan("O-O"), "e1g1");
  assert.equal(lan("e5f6"), "e5f6");
  assert.equal(lan("a8=N"), "a7a8n");
});

test("the ways a game can end", () => {
  const end = (fen) => {
    const game = new GameLine();
    game.load(fen);
    return ending(game.at());
  };
  assert.deepEqual(ending(play("f3", "e5", "g4", "Qh4").at()), { winner: "b", reason: "Checkmate" });
  assert.equal(end("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").reason, "Stalemate");
  assert.equal(end("7k/8/6K1/8/8/8/8/8 b - - 0 1").reason, "Not enough pieces to win");
  assert.match(end("7k/8/6K1/8/8/8/8/R7 b - - 100 90").reason, /^Fifty/);
  const shuffle = ["Nf3", "Nf6", "Ng1", "Ng8"];
  assert.equal(ending(play(...shuffle).at()), null);
  assert.match(ending(play(...shuffle, ...shuffle).at()).reason, /three times/);
});

test("FEN and PGN are told apart, and bad ones explained", () => {
  const game = new GameLine();
  game.load('[Event "x"]\n\n1. e4 {best} e5 (1... c5) 2. Nf3 *');
  assert.deepEqual(game.moves.map((m) => m.san), ["e4", "e5", "Nf3"]);
  assert.equal(game.ply, 0);
  const again = new GameLine();
  again.load(game.pgn());
  assert.equal(again.moves.length, 3);
  assert.throws(() => game.load("8/8/8/8/8/8/8/8 w - - 0 1"), /FEN is not valid/);
  assert.throws(() => game.load("hello there"), /FEN or a PGN|No moves/);
  assert.throws(() => game.load(" "), /Paste/);
  assert.equal(game.moves.length, 3, "a failed load changes nothing");

  const black = new GameLine();
  black.load("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1");
  black.play("c5");
  const copy = new GameLine();
  copy.load(black.pgn());
  assert.equal(copy.start, black.start);
});

test("engine lines and scores", () => {
  const info = parseLine("info depth 9 seldepth 14 score cp -31 nodes 1200 nps 99 hashfull 0 time 12 pv e7e5 g1f3");
  assert.deepEqual(info.score, { cp: -31 });
  assert.deepEqual(info.line, ["e7e5", "g1f3"]);
  assert.equal(formatScore(forWhite(info.score, "b")), "+0.31");
  assert.equal(formatScore(forWhite({ mate: 2 }, "b")), "−#2");
  assert.equal(formatScore({ cp: 0 }), "0.00");
  assert.equal(whiteShare({ cp: 0 }), 0.5);
  assert.equal(parseLine("bestmove 0000").move, null);
});
