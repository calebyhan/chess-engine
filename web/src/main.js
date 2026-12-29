import "@fontsource-variable/archivo/wdth.css";
import "cm-chessboard/assets/chessboard.css";
import "cm-chessboard/assets/extensions/arrows/arrows.css";
import "cm-chessboard/assets/extensions/markers/markers.css";
import "cm-chessboard/assets/extensions/promotion-dialog/promotion-dialog.css";
import "./style.css";
import { Chess } from "chess.js";
import { Chessboard, INPUT_EVENT_TYPE } from "cm-chessboard/src/Chessboard.js";
import { Arrows } from "cm-chessboard/src/extensions/arrows/Arrows.js";
import { MARKER_TYPE, Markers } from "cm-chessboard/src/extensions/markers/Markers.js";
import { PromotionDialog } from "cm-chessboard/src/extensions/promotion-dialog/PromotionDialog.js";
import arrowsUrl from "cm-chessboard/assets/extensions/arrows/arrows.svg?url";
import markersUrl from "cm-chessboard/assets/extensions/markers/markers.svg?url";
import piecesUrl from "cm-chessboard/assets/pieces/standard.svg?url";
import { Engine, isSupported } from "./engine.js";
import { GameLine, ending } from "./game.js";
import { ANALYSIS, LEVELS } from "./levels.js";
import { formatScore, forWhite, whiteShare } from "./uci.js";

const $ = (id) => document.getElementById(id);
const LAST_MOVE = { class: "last-move", slice: "markerSquare" };
const BEST_MOVE = { class: "arrow-best" };
const SIDES = { w: "White", b: "Black" };

const game = new GameLine();
const engine = new Engine();
let ready = false;
let mode = "play";
let player = "w";
let resigned = false;
/** Whether analysis is on. */
let analysing = true;
/** A problem to show in place of the usual status. */
let problem = "";
/** Changes whenever an answer from the engine would come too late. */
let turnId = 0;

const board = new Chessboard($("board"), {
  position: game.start,
  style: {
    cssClass: "engine",
    pieces: { file: piecesUrl },
    animationDuration: matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 200,
  },
  extensions: [
    { class: Markers, props: { autoMarkers: MARKER_TYPE.frame, sprite: markersUrl } },
    { class: Arrows, props: { sprite: arrowsUrl } },
    { class: PromotionDialog },
  ],
});

// ---- Playing moves

/** Whether the person may move now, given the position on the board. */
function mayMove(chess) {
  if (ending(chess)) return false;
  return mode === "analyse" || (!resigned && game.atEnd && chess.turn() === player);
}

function onBoardInput(event) {
  const chess = game.at();
  if (event.type === INPUT_EVENT_TYPE.moveInputStarted) {
    const moves = chess.moves({ square: event.squareFrom, verbose: true });
    for (const move of moves) {
      board.addMarker(move.captured ? MARKER_TYPE.bevel : MARKER_TYPE.dot, move.to);
    }
    return moves.length > 0;
  }
  if (event.type === INPUT_EVENT_TYPE.validateMoveInput) {
    const { squareFrom: from, squareTo: to } = event;
    const matching = chess.moves({ square: from, verbose: true }).filter((m) => m.to === to);
    if (!matching.length) return false;
    if (matching[0].promotion) {
      board.showPromotionDialog(to, chess.turn(), (result) => {
        if (result?.piece) playMove(from + to + result.piece.charAt(1));
        else update();
      });
    } else {
      // The board first has to finish its own handling of the move.
      setTimeout(() => playMove(from + to));
    }
    return true;
  }
  if (event.type !== INPUT_EVENT_TYPE.movingOverSquare) {
    board.removeMarkers(MARKER_TYPE.dot);
    board.removeMarkers(MARKER_TYPE.bevel);
  }
}

function playMove(move) {
  if (!mayMove(game.at())) return false;
  if (!game.play(move)) return false;
  update();
  return true;
}

// ---- The engine

/** Shows the current state and gives the engine what it has to do in it. */
function update() {
  turnId += 1;
  problem = "";
  engine.stop();
  render();
  if (!ready) return;
  const chess = game.at();
  if (ending(chess)) return;
  if (mode === "analyse") analyse(chess);
  else if (!resigned && game.atEnd && chess.turn() !== player) reply();
}

function request(level, onInfo) {
  const moves = game.moves.slice(0, game.ply).map((m) => m.lan);
  return engine.search({ fen: game.start, moves, level, onInfo });
}

async function reply() {
  const id = turnId;
  try {
    // A short pause, because an instant answer is hard to follow.
    const pause = new Promise((resolve) => setTimeout(resolve, 350));
    const [{ move }] = await Promise.all([request(LEVELS[$("level").value]), pause]);
    if (id !== turnId) return;
    if (!game.play(move)) throw new Error(`it chose ${move}, which is not legal`);
    update();
  } catch (e) {
    if (id === turnId) fail(e);
  }
}

async function analyse(chess) {
  if (!analysing) return;
  const id = turnId;
  // Holding down an arrow key should not start a search for every position.
  await new Promise((resolve) => setTimeout(resolve, 120));
  if (id !== turnId) return;
  try {
    await request(ANALYSIS, (info) => {
      if (id === turnId) showAnalysis(chess, info);
    });
    if (id === turnId) $("status").textContent = "Analysis finished";
  } catch (e) {
    if (id === turnId) fail(e);
  }
}

function showAnalysis(chess, info) {
  const score = forWhite(info.score, chess.turn());
  showScore(score);
  const millions = info.nodes / 1e6;
  $("depth").textContent =
    `Depth ${info.depth}, ${millions < 10 ? millions.toFixed(1) : millions.toFixed(0)} million positions`;
  $("line").textContent = lineText(chess.fen(), info.line.slice(0, 12));
  board.removeArrows(BEST_MOVE);
  const [best] = info.line;
  if (best) board.addArrow(BEST_MOVE, best.slice(0, 2), best.slice(2, 4));
}

function showScore(score) {
  const text = formatScore(score);
  $("score").textContent = text;
  $("bar").firstElementChild.style.height = `${whiteShare(score) * 100}%`;
  $("bar").setAttribute("aria-label", `Evaluation for White: ${text}`);
}

/** Moves in the usual notation, with numbers. */
function lineText(fen, line) {
  const chess = new Chess(fen);
  return line
    .map((uci, i) => {
      const number = chess.moveNumber();
      const prefix = chess.turn() === "w" ? `${number}. ` : i === 0 ? `${number}… ` : "";
      return prefix + chess.move(uci).san;
    })
    .join(" ");
}

function fail(error) {
  problem = `The engine had a problem: ${error.message}`;
  console.error(error);
  render();
}

// ---- Showing the state

function statusText(chess) {
  if (problem) return problem;
  if (resigned && mode === "play") return `You resigned. ${SIDES[player === "w" ? "b" : "w"]} wins.`;
  const end = ending(chess);
  if (end) return `${end.reason}. ${end.winner ? `${SIDES[end.winner]} wins.` : "Draw."}`;
  if (mode === "analyse") return `${SIDES[chess.turn()]} to move`;
  if (!game.atEnd) return "Looking back. Go to the last position to play on.";
  if (chess.turn() === player) return chess.isCheck() ? "You are in check" : "Your move";
  return ready ? "The engine is thinking" : "The engine is still loading";
}

function render() {
  const chess = game.at();
  const end = ending(chess);
  const playing = mode === "play";

  board.disableMoveInput();
  board.removeMarkers();
  board.removeArrows();
  board.setPosition(chess.fen(), true);
  const last = game.moves[game.ply - 1];
  if (last) for (const square of [last.from, last.to]) board.addMarker(LAST_MOVE, square);
  if (mayMove(chess)) board.enableMoveInput(onBoardInput, chess.turn());

  $("status").textContent = statusText(chess);
  $("status").classList.toggle("error", problem !== "");
  $("play-tab").setAttribute("aria-pressed", playing);
  $("analyse-tab").setAttribute("aria-pressed", !playing);
  for (const id of ["play", "play-actions"]) $(id).hidden = !playing;
  for (const id of ["analysis", "import", "bar"]) $(id).hidden = playing;

  $("toggle").textContent = analysing ? "Stop" : "Start";
  $("score").textContent = "–";
  $("depth").textContent = "";
  $("line").textContent = "";
  if (end) {
    // The bar shows the result. A drawn game is level.
    showScore({ cp: 0 });
    $("score").textContent = end.winner ? (end.winner === "w" ? "1–0" : "0–1") : "½–½";
    if (end.winner) $("bar").firstElementChild.style.height = end.winner === "w" ? "100%" : "0%";
  }

  $("first").disabled = $("previous").disabled = game.ply === 0;
  $("next").disabled = $("last").disabled = game.atEnd;
  $("take-back").disabled = !movesToTakeBack();
  $("resign").disabled = resigned || !!ending(game.at(game.moves.length)) || !game.moves.length;
  renderMoves();
}

function renderMoves() {
  const rows = [];
  const buttons = game.moves.map((move, i) => {
    const button = document.createElement("button");
    button.textContent = move.san;
    if (i === game.ply - 1) button.setAttribute("aria-current", "true");
    button.onclick = () => goTo(i + 1);
    return button;
  });
  const first = new Chess(game.start);
  let number = first.moveNumber();
  // A game that starts with Black has a gap where White's move would be.
  if (first.turn() === "b" && buttons.length) buttons.unshift(document.createElement("span"));
  for (let i = 0; i < buttons.length; i += 2) {
    const row = document.createElement("li");
    const label = document.createElement("span");
    label.textContent = `${number++}.`;
    row.append(label, buttons[i], buttons[i + 1] ?? document.createElement("span"));
    rows.push(row);
  }
  const list = $("moves");
  list.replaceChildren(...rows);
  const current = list.querySelector("[aria-current]");
  // Scrolls the list only, and never the page.
  list.scrollTop = current ? current.offsetTop - list.offsetTop - list.clientHeight / 2 : 0;
}

// ---- Controls

function goTo(ply) {
  game.goTo(ply);
  update();
}

function flipTo(color) {
  board.setOrientation(color);
  $("bar").classList.toggle("flipped", color === "b");
}

/** How many moves to remove so that it is the person's turn again. */
function movesToTakeBack() {
  const first = new Chess(game.start).turn();
  const turnAt = (ply) => (ply % 2 === 0 ? first : first === "w" ? "b" : "w");
  for (let ply = game.moves.length - 1; ply >= 0; ply--) {
    if (turnAt(ply) === player) return game.moves.length - ply;
  }
  return 0;
}

LEVELS.forEach(({ name }, i) => $("level").add(new Option(name, i)));
$("level").value = 2;

$("new").onclick = () => {
  const side = $("side").value;
  player = side === "r" ? (Math.random() < 0.5 ? "w" : "b") : side;
  resigned = false;
  game.reset();
  flipTo(player);
  update();
};
$("take-back").onclick = () => {
  resigned = false;
  game.takeBack(movesToTakeBack());
  update();
};
$("resign").onclick = () => {
  resigned = true;
  update();
};
$("play-tab").onclick = () => {
  if (mode === "play") return;
  mode = "play";
  resigned = false;
  // The person goes on from the position on the board, for the side to move.
  game.takeBack(game.moves.length - game.ply);
  player = game.at().turn();
  $("side").value = player;
  flipTo(player);
  update();
};
$("analyse-tab").onclick = () => {
  if (mode === "analyse") return;
  mode = "analyse";
  update();
};
$("toggle").onclick = () => {
  analysing = !analysing;
  update();
};
$("first").onclick = () => goTo(0);
$("previous").onclick = () => goTo(game.ply - 1);
$("next").onclick = () => goTo(game.ply + 1);
$("last").onclick = () => goTo(game.moves.length);
$("flip").onclick = () => flipTo(board.getOrientation() === "w" ? "b" : "w");
$("clear").onclick = () => {
  game.reset();
  update();
};
$("type").onsubmit = (event) => {
  event.preventDefault();
  const typed = $("typed").value.trim();
  if (!typed) return;
  if (playMove(typed)) $("typed").value = "";
  else $("status").textContent = `${typed} cannot be played now`;
};
$("import").onsubmit = (event) => {
  event.preventDefault();
  $("import-error").textContent = "";
  try {
    game.load($("text").value);
    update();
  } catch (e) {
    $("import-error").textContent = e.message;
  }
};
for (const [id, text] of [
  ["copy-fen", () => game.at().fen()],
  ["copy-pgn", () => game.pgn()],
]) {
  $(id).onclick = async () => {
    try {
      await navigator.clipboard.writeText(text());
      $("status").textContent = "Copied";
    } catch {
      // Not every browser allows it. The text can then be copied by hand.
      $("text").value = text();
      $("text").select();
    }
  };
}
addEventListener("keydown", (event) => {
  if (event.target.closest?.("input, textarea, select, svg") || event.altKey || event.ctrlKey || event.metaKey) return;
  if (event.key === "ArrowLeft") goTo(game.ply - 1);
  else if (event.key === "ArrowRight") goTo(game.ply + 1);
  else return;
  event.preventDefault();
});

// ---- Start

render();
if (isSupported()) {
  try {
    await engine.load((bytes) => {
      if (mode === "play" && !game.moves.length) {
        $("status").textContent = `Loading the engine, ${(bytes / 1e6).toFixed(0)} of 10 MB`;
      }
    });
    ready = true;
    update();
  } catch (e) {
    problem = "The engine could not be loaded. Reload the page to try again.";
    console.error(e);
    render();
  }
} else {
  problem = "This browser is too old to run the engine. Chrome 91, Firefox 89 and Safari 16.4 or later can.";
  render();
}

/** For checks from the browser's console. */
globalThis.bench = () => engine.bench();
