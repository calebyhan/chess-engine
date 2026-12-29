// Everything the page does, without a page: one game, played against the engine or
// analysed with it. A design shows `session.state` and calls the methods. It never has
// to talk to the engine or to know the rules of chess.
//
//   const session = new Session(new Engine());
//   session.subscribe((state) => draw(state));
//   session.start();
//
// `subscribe` and `state` have the form that React's useSyncExternalStore and Svelte's
// stores expect: a new object for every change, and the same one until then.
import { Chess } from "chess.js";
import { GameLine, ending } from "./game.js";
import { ANALYSIS, LEVELS } from "./levels.js";
import { formatScore, forWhite, whiteShare } from "./uci.js";

/**
 * @typedef {"w" | "b"} Side
 *
 * @typedef {object} PlayedMove
 * @property {string} san For people, such as "Nf3".
 * @property {string} uci For computers, such as "g1f3" or "a7a8q".
 * @property {string} from
 * @property {string} to
 * @property {Side} color
 * @property {number} number The move number, which White and Black share.
 *
 * @typedef {object} Analysis All scores are for White.
 * @property {{ cp?: number, mate?: number }} score Hundredths of a pawn, or moves to mate.
 * @property {string} scoreText Such as "+0.34" or "−#3".
 * @property {number} whiteShare From 0 (Black wins) to 1 (White wins), for a bar.
 * @property {number} depth
 * @property {number} nodes Positions searched.
 * @property {number} speed Positions a second.
 * @property {PlayedMove[]} line The best moves from here on.
 * @property {boolean} finished Whether the engine has stopped looking.
 *
 * @typedef {object} State
 * @property {"loading" | "ready" | "unsupported" | "failed"} engine
 * @property {number} loadedBytes How much of the engine has arrived, of about 10 MB.
 * @property {string | null} error A problem of the engine, in words.
 * @property {"play" | "analyse"} mode
 * @property {number} level An index into LEVELS.
 * @property {Side} player The side the person plays.
 * @property {string} fen The position on the board.
 * @property {Side} turn
 * @property {boolean} check
 * @property {PlayedMove[]} moves All moves, also those after the position on the board.
 * @property {number} ply How many of them have been played on the board.
 * @property {PlayedMove | null} lastMove
 * @property {{ winner: Side | null, reason: string } | null} result
 * @property {boolean} resigned
 * @property {boolean} canMove Whether the person may move a piece now.
 * @property {boolean} canTakeBack
 * @property {boolean} canResign
 * @property {boolean} thinking Whether the engine is choosing a move.
 * @property {boolean} analysing Whether analysis is switched on.
 * @property {Analysis | null} analysis
 */

const other = (side) => (side === "w" ? "b" : "w");
const wait = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

export class Session {
  #engine;
  #delays;
  #game = new GameLine();
  #listeners = new Set();
  /** Changes with every new task for the engine, to recognise answers that come too late. */
  #task = 0;
  /** @type {State} */
  #state;

  /** `delays` are in milliseconds: before the engine's reply, because an instant one is
   * hard to follow, and before analysis, for people who hold down an arrow key. */
  constructor(engine, delays = { reply: 350, analysis: 120 }) {
    this.#engine = engine;
    this.#delays = delays;
    this.#state = {
      engine: "loading",
      loadedBytes: 0,
      error: null,
      mode: "play",
      level: 2,
      player: "w",
      resigned: false,
      thinking: false,
      analysing: true,
      analysis: null,
      ...this.#position("play", "w", false),
    };
  }

  /** @returns {State} */
  get state() {
    return this.#state;
  }

  /** Calls `listener` with every new state. Returns a function that ends this. */
  subscribe = (listener) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  /** Loads the engine. A person can already move before it is there. */
  async start() {
    if (!this.#engine.isSupported()) return this.#set({ engine: "unsupported" });
    this.#set({ engine: "loading", loadedBytes: 0 });
    try {
      await this.#engine.load((loadedBytes) => this.#set({ loadedBytes }));
    } catch (e) {
      console.error(e);
      return this.#set({ engine: "failed", error: e.message });
    }
    this.#set({ engine: "ready" });
    this.#update();
  }

  // ---- What a person can do

  /** The moves of the piece on `square`, to show where it can go.
   * @returns {{ to: string, capture: boolean, promotion: boolean }[]} */
  movesFrom(square) {
    if (!this.#state.canMove) return [];
    const targets = new Map();
    for (const m of this.#game.at().moves({ square, verbose: true })) {
      targets.set(m.to, { to: m.to, capture: !!m.captured, promotion: !!m.promotion });
    }
    return [...targets.values()];
  }

  /** Plays "e2e4", "a7a8q" or "Nf3". Returns whether that was possible. */
  move(move) {
    if (!this.#state.canMove || !this.#game.play(move)) return false;
    this.#update();
    return true;
  }

  /** Starts a game. `player` is the side of the person, or "random". */
  newGame({ player = this.#state.player, level = this.#state.level } = {}) {
    const side = player === "random" ? (Math.random() < 0.5 ? "w" : "b") : player;
    this.#game.reset();
    this.#update({ mode: "play", player: side, level, resigned: false });
  }

  /** Also during a game. It counts from the engine's next move. */
  setLevel(level) {
    this.#set({ level });
  }

  /** Goes back to the person's last turn. */
  takeBack() {
    if (!this.#state.canTakeBack) return;
    this.#game.takeBack(this.#movesToTakeBack(this.#state.player));
    this.#update({ resigned: false });
  }

  resign() {
    if (this.#state.canResign) this.#update({ resigned: true });
  }

  /** "analyse" keeps the game. "play" goes on from the position on the board, with the
   * person taking the side to move. */
  setMode(mode) {
    if (mode === this.#state.mode) return;
    if (mode === "analyse") return this.#update({ mode });
    this.#game.takeBack(this.#game.moves.length - this.#game.ply);
    this.#update({ mode, player: this.#game.at().turn(), resigned: false });
  }

  setAnalysing(analysing) {
    this.#update({ analysing });
  }

  /** Shows the position after `ply` moves. */
  goTo(ply) {
    this.#game.goTo(ply);
    this.#update();
  }

  /** Analyses a FEN or PGN. Throws an error with a text for people if it is neither. */
  load(text) {
    this.#game.load(text);
    this.#update({ mode: "analyse", resigned: false });
  }

  /** Back to the starting position, in the same mode. */
  clear() {
    this.#game.reset();
    this.#update({ resigned: false });
  }

  pgn() {
    return this.#game.pgn();
  }

  // ---- State

  #set(changes) {
    this.#state = { ...this.#state, ...changes };
    for (const listener of this.#listeners) listener(this.#state);
  }

  /** What follows from the game itself. */
  #position(mode, player, resigned) {
    const game = this.#game;
    const chess = game.at();
    const moves = playedMoves(game.moves);
    const given = mode === "play" && resigned;
    const result = given ? { winner: other(player), reason: "Resignation" } : ending(chess);
    const over = !!ending(game.at(game.moves.length));
    const theirTurn = mode === "analyse" || (game.atEnd && chess.turn() === player);
    return {
      fen: chess.fen(),
      turn: chess.turn(),
      check: chess.isCheck(),
      moves,
      ply: game.ply,
      lastMove: moves[game.ply - 1] ?? null,
      result,
      canMove: !result && theirTurn,
      canTakeBack: mode === "play" && this.#movesToTakeBack(player) > 0,
      canResign: mode === "play" && !resigned && !over && moves.length > 0,
    };
  }

  /** How many moves to remove so that it is the person's turn again. */
  #movesToTakeBack(player) {
    const { moves } = this.#game;
    const last = moves.findLastIndex((m) => m.color === player);
    return last < 0 ? 0 : moves.length - last;
  }

  /** Shows a changed game and gives the engine what there is to do in it. */
  #update(changes = {}) {
    this.#task += 1;
    this.#engine.stop();
    const { mode, player, resigned, analysing, engine } = { ...this.#state, ...changes };
    const position = this.#position(mode, player, resigned);
    const busy = engine === "ready" && !position.result;
    const thinking = busy && mode === "play" && this.#game.atEnd && position.turn !== player;
    this.#set({
      ...changes,
      ...position,
      thinking,
      analysis: null,
      error: engine === "ready" ? null : this.#state.error,
    });
    // A listener may already have changed the game again.
    if (this.#state.fen !== position.fen) return;
    if (thinking) this.#reply();
    else if (busy && mode === "analyse" && analysing) this.#analyse();
  }

  // ---- The engine

  #search(level, onInfo) {
    const moves = this.#game.moves.slice(0, this.#game.ply).map((m) => m.lan);
    return this.#engine.search({ fen: this.#game.start, moves, level, onInfo });
  }

  async #reply() {
    const task = this.#task;
    try {
      const pause = wait(this.#delays.reply);
      const [{ move }] = await Promise.all([this.#search(LEVELS[this.#state.level]), pause]);
      if (task !== this.#task) return;
      if (!this.#game.play(move)) throw new Error(`it chose ${move}, which is not legal`);
      this.#update();
    } catch (e) {
      this.#fail(e, task);
    }
  }

  async #analyse() {
    const task = this.#task;
    const { fen } = this.#state;
    await wait(this.#delays.analysis);
    if (task !== this.#task) return;
    try {
      await this.#search(ANALYSIS, (info) => {
        if (task === this.#task) this.#set({ analysis: describe(fen, info) });
      });
      if (task !== this.#task || !this.#state.analysis) return;
      this.#set({ analysis: { ...this.#state.analysis, finished: true } });
    } catch (e) {
      this.#fail(e, task);
    }
  }

  #fail(error, task) {
    if (task !== this.#task) return;
    console.error(error);
    this.#set({ error: error.message, thinking: false });
  }
}

/** Moves as chess.js describes them, in the form of the state. */
function playedMoves(moves) {
  return moves.map(({ san, lan, from, to, color, before }) => {
    const number = Number(before.split(" ")[5]);
    return { san, uci: lan, from, to, color, number };
  });
}

/** @returns {Analysis} */
function describe(fen, info) {
  const chess = new Chess(fen);
  const score = forWhite(info.score, chess.turn());
  return {
    score,
    scoreText: formatScore(score),
    whiteShare: whiteShare(score),
    depth: info.depth,
    nodes: info.nodes,
    speed: info.speed,
    line: playedMoves(info.line.map((move) => chess.move(move))),
    finished: false,
  };
}

/** Moves with their numbers, such as "3… g6 4. Qd1". */
export function lineText(moves) {
  return moves
    .map(({ san, color, number }, i) => {
      if (color === "w") return `${number}. ${san}`;
      return i === 0 ? `${number}… ${san}` : san;
    })
    .join(" ");
}
