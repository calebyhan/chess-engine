import "@fontsource-variable/archivo/wdth.css";
import "cm-chessboard/assets/chessboard.css";
import "cm-chessboard/assets/extensions/arrows/arrows.css";
import "cm-chessboard/assets/extensions/markers/markers.css";
import "cm-chessboard/assets/extensions/promotion-dialog/promotion-dialog.css";
import "./style.css";
import { Chessboard, INPUT_EVENT_TYPE } from "cm-chessboard/src/Chessboard.js";
import { Arrows } from "cm-chessboard/src/extensions/arrows/Arrows.js";
import { MARKER_TYPE, Markers } from "cm-chessboard/src/extensions/markers/Markers.js";
import { PromotionDialog } from "cm-chessboard/src/extensions/promotion-dialog/PromotionDialog.js";
import arrowsUrl from "cm-chessboard/assets/extensions/arrows/arrows.svg?url";
import markersUrl from "cm-chessboard/assets/extensions/markers/markers.svg?url";
import piecesUrl from "cm-chessboard/assets/pieces/standard.svg?url";
import { Engine, LEVELS, Session, lineText } from "../core/index.js";

const $ = (id) => document.getElementById(id);
const LAST_MOVE = { class: "last-move", slice: "markerSquare" };
const BEST_MOVE = { class: "arrow-best" };
const SIDES = { w: "White", b: "Black" };

const session = new Session(new Engine());

const board = new Chessboard($("board"), {
  position: session.state.fen,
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

// ---- The board

function onBoardInput(event) {
  if (event.type === INPUT_EVENT_TYPE.moveInputStarted) {
    const moves = session.movesFrom(event.squareFrom);
    for (const { to, capture } of moves) {
      board.addMarker(capture ? MARKER_TYPE.bevel : MARKER_TYPE.dot, to);
    }
    return moves.length > 0;
  }
  if (event.type === INPUT_EVENT_TYPE.validateMoveInput) {
    const { squareFrom: from, squareTo: to } = event;
    const move = session.movesFrom(from).find((m) => m.to === to);
    if (!move) return false;
    if (move.promotion) {
      board.showPromotionDialog(to, session.state.turn, (result) => {
        if (result?.piece) session.move(from + to + result.piece.charAt(1));
        else drawBoard(session.state);
      });
    } else {
      // The board first has to finish its own handling of the move.
      setTimeout(() => session.move(from + to));
    }
    return true;
  }
  if (event.type !== INPUT_EVENT_TYPE.movingOverSquare) {
    board.removeMarkers(MARKER_TYPE.dot);
    board.removeMarkers(MARKER_TYPE.bevel);
  }
}

function drawBoard(state) {
  board.disableMoveInput();
  board.removeMarkers();
  board.setPosition(state.fen, true);
  const last = state.lastMove;
  if (last) for (const square of [last.from, last.to]) board.addMarker(LAST_MOVE, square);
  if (state.canMove) board.enableMoveInput(onBoardInput, state.turn);
}

function flipTo(side) {
  board.setOrientation(side);
  $("bar").classList.toggle("flipped", side === "b");
}

// ---- Showing the state

function statusText(state) {
  const { result, mode } = state;
  if (state.engine === "failed") return "The engine could not be loaded. Reload the page to try again.";
  if (state.engine === "unsupported") {
    return "This browser is too old to run the engine. Chrome 91, Firefox 89 and Safari 16.4 or later can.";
  }
  if (state.error) return `The engine had a problem: ${state.error}`;
  if (result) {
    const reason = state.resigned && mode === "play" ? "You resigned" : result.reason;
    return `${reason}. ${result.winner ? `${SIDES[result.winner]} wins.` : "Draw."}`;
  }
  if (state.engine === "loading" && !state.moves.length) {
    return `Loading the engine, ${(state.loadedBytes / 1e6).toFixed(0)} of 10 MB`;
  }
  if (mode === "analyse") return `${SIDES[state.turn]} to move`;
  if (state.ply < state.moves.length) return "Looking back. Go to the last position to play on.";
  if (state.canMove) return state.check ? "You are in check" : "Your move";
  return state.engine === "ready" ? "The engine is thinking" : "The engine is still loading";
}

function drawAnalysis({ analysis, result }) {
  let score = analysis?.scoreText ?? "–";
  let share = analysis?.whiteShare ?? 0.5;
  if (result) {
    score = { w: "1–0", b: "0–1" }[result.winner] ?? "½–½";
    share = { w: 1, b: 0 }[result.winner] ?? 0.5;
  }
  $("score").textContent = score;
  $("bar").firstElementChild.style.height = `${share * 100}%`;
  $("bar").setAttribute("aria-label", `Evaluation for White: ${score}`);
  const millions = (analysis?.nodes ?? 0) / 1e6;
  $("depth").textContent = analysis
    ? `Depth ${analysis.depth}, ${millions.toFixed(millions < 10 ? 1 : 0)} million positions${analysis.finished ? ", finished" : ""}`
    : "";
  $("line").textContent = analysis ? lineText(analysis.line.slice(0, 12)) : "";
  board.removeArrows();
  const best = analysis?.line[0];
  if (best) board.addArrow(BEST_MOVE, best.from, best.to);
}

function drawMoves({ moves, ply }) {
  const rows = new Map();
  moves.forEach((move, i) => {
    if (!rows.has(move.number)) {
      const label = document.createElement("span");
      label.textContent = `${move.number}.`;
      // A game that starts with Black has a gap where White's move would be.
      const gap = move.color === "b" ? [document.createElement("span")] : [];
      const row = document.createElement("li");
      row.append(label, ...gap);
      rows.set(move.number, row);
    }
    const button = document.createElement("button");
    button.textContent = move.san;
    if (i === ply - 1) button.setAttribute("aria-current", "true");
    button.onclick = () => session.goTo(i + 1);
    rows.get(move.number).append(button);
  });
  // The rows share one grid, so a missing last move needs its place too.
  if (moves.at(-1)?.color === "w") [...rows.values()].at(-1).append(document.createElement("span"));
  const list = $("moves");
  list.replaceChildren(...rows.values());
  const current = list.querySelector("[aria-current]");
  // Scrolls the list only, and never the page.
  list.scrollTop = current ? current.offsetTop - list.offsetTop - list.clientHeight / 2 : 0;
}

/** The state that is on the screen. */
let shown = {};

function draw(state) {
  const changed = (...names) => names.some((name) => state[name] !== shown[name]);
  const playing = state.mode === "play";
  if (changed("fen", "moves", "ply", "canMove")) drawBoard(state);
  if (changed("moves", "ply")) drawMoves(state);
  if (changed("analysis", "result", "fen")) drawAnalysis(state);
  if (changed("player") && shown.player) flipTo(state.player);

  $("status").textContent = statusText(state);
  $("status").classList.toggle("error", !!state.error || state.engine === "unsupported");
  $("play-tab").setAttribute("aria-pressed", playing);
  $("analyse-tab").setAttribute("aria-pressed", !playing);
  for (const id of ["play", "play-actions"]) $(id).hidden = !playing;
  for (const id of ["analysis", "import", "bar"]) $(id).hidden = playing;
  $("level").value = state.level;
  $("toggle").textContent = state.analysing ? "Stop" : "Start";
  $("first").disabled = $("previous").disabled = state.ply === 0;
  $("next").disabled = $("last").disabled = state.ply === state.moves.length;
  $("take-back").disabled = !state.canTakeBack;
  $("resign").disabled = !state.canResign;
  shown = state;
}

// ---- Controls

LEVELS.forEach(({ name }, i) => $("level").add(new Option(name, i)));
$("level").onchange = () => session.setLevel(Number($("level").value));
$("new").onclick = () => {
  session.newGame({ player: $("side").value });
  flipTo(session.state.player);
};
$("take-back").onclick = () => session.takeBack();
$("resign").onclick = () => session.resign();
$("play-tab").onclick = () => {
  session.setMode("play");
  $("side").value = session.state.player;
};
$("analyse-tab").onclick = () => session.setMode("analyse");
$("toggle").onclick = () => session.setAnalysing(!session.state.analysing);
$("first").onclick = () => session.goTo(0);
$("previous").onclick = () => session.goTo(session.state.ply - 1);
$("next").onclick = () => session.goTo(session.state.ply + 1);
$("last").onclick = () => session.goTo(session.state.moves.length);
$("flip").onclick = () => flipTo(board.getOrientation() === "w" ? "b" : "w");
$("clear").onclick = () => session.clear();
$("type").onsubmit = (event) => {
  event.preventDefault();
  const typed = $("typed").value.trim();
  if (!typed) return;
  if (session.move(typed)) $("typed").value = "";
  else $("status").textContent = `${typed} cannot be played now`;
};
$("import").onsubmit = (event) => {
  event.preventDefault();
  $("import-error").textContent = "";
  try {
    session.load($("text").value);
  } catch (e) {
    $("import-error").textContent = e.message;
  }
};
for (const [id, text] of [
  ["copy-fen", () => session.state.fen],
  ["copy-pgn", () => session.pgn()],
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
  if (event.target.closest?.("input, textarea, select, svg")) return;
  if (event.altKey || event.ctrlKey || event.metaKey) return;
  if (event.key === "ArrowLeft") session.goTo(session.state.ply - 1);
  else if (event.key === "ArrowRight") session.goTo(session.state.ply + 1);
  else return;
  event.preventDefault();
});

// ---- Start

draw(session.state);
session.subscribe(draw);
session.start();
