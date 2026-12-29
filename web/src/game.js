// A line of moves from a starting position, and the place in it that is on the board.
import { Chess, DEFAULT_POSITION } from "chess.js";

export class GameLine {
  start = DEFAULT_POSITION;
  /** Moves as chess.js describes them. */
  moves = [];
  /** How many of the moves have been played on the board. */
  ply = 0;

  /** The game up to `ply`, with its history, which draws by repetition need. */
  at(ply = this.ply) {
    const chess = new Chess(this.start);
    for (const { lan } of this.moves.slice(0, ply)) chess.move(lan);
    return chess;
  }

  get atEnd() {
    return this.ply === this.moves.length;
  }

  /** Plays a move from where the board is and drops any moves that came after. Returns
   * whether the move is legal. Takes the notation "Nf3" as well as "g1f3". */
  play(move) {
    const chess = this.at();
    let played;
    try {
      played = chess.move(move);
    } catch {
      return false;
    }
    const next = this.moves[this.ply];
    if (next?.lan !== played.lan) this.moves = [...this.moves.slice(0, this.ply), played];
    this.ply += 1;
    return true;
  }

  goTo(ply) {
    this.ply = Math.max(0, Math.min(ply, this.moves.length));
  }

  /** Removes the last `count` moves. */
  takeBack(count) {
    this.moves = this.moves.slice(0, Math.max(0, this.moves.length - count));
    this.ply = this.moves.length;
  }

  reset() {
    this.start = DEFAULT_POSITION;
    this.moves = [];
    this.ply = 0;
  }

  /** Replaces everything with a FEN or a PGN. Throws an error that says what is wrong. */
  load(text) {
    const input = text.trim();
    if (!input) throw new Error("Paste a FEN or a PGN first.");
    // A FEN starts with eight ranks, which nothing in a PGN looks like.
    if (/^([1-8pnbrqk]+\/){7}[1-8pnbrqk]+(\s|$)/i.test(input)) {
      try {
        this.start = new Chess(input).fen();
      } catch (e) {
        throw new Error(`This FEN is not valid: ${e.message.replace(/^Invalid FEN: /, "")}.`);
      }
      this.moves = [];
      this.ply = 0;
      return;
    }
    const chess = new Chess();
    try {
      chess.loadPgn(input);
    } catch {
      throw new Error("This is not a FEN or a PGN that can be read.");
    }
    const moves = chess.history({ verbose: true });
    if (!moves.length) throw new Error("No moves were found in this text.");
    this.start = moves[0].before;
    this.moves = moves;
    this.ply = 0;
  }

  pgn() {
    return this.at(this.moves.length).pgn();
  }
}

/** Why the game is over in this position, or null. */
export function ending(chess) {
  if (chess.isCheckmate()) {
    return { winner: chess.turn() === "w" ? "b" : "w", reason: "Checkmate" };
  }
  const draws = [
    [chess.isStalemate(), "Stalemate"],
    [chess.isInsufficientMaterial(), "Not enough pieces to win"],
    [chess.isThreefoldRepetition(), "The position came up three times"],
    [chess.isDrawByFiftyMoves(), "Fifty moves without a capture or pawn move"],
  ];
  const draw = draws.find(([is]) => is);
  return draw ? { winner: null, reason: draw[1] } : null;
}
