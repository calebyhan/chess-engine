import "@fontsource-variable/libre-franklin";
import "@fontsource-variable/source-serif-4";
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
    showCoordinates: false,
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

let requestedOrientation = "w";
let orientationTask = Promise.resolve();

function drawCoordinates() {
  const white = board.getOrientation() === "w";
  for (const [id, values] of [
    ["rank-labels", white ? "87654321" : "12345678"],
    ["file-labels", white ? "abcdefgh" : "hgfedcba"],
  ]) {
    $(id).replaceChildren(...Array.from(values, (value) => {
      const label = document.createElement("span");
      label.textContent = value;
      return label;
    }));
  }
  $("bar").classList.toggle("flipped", !white);
}

function flipTo(side) {
  requestedOrientation = side;
  // The board library allows only one orientation change at a time.
  orientationTask = orientationTask.then(async () => {
    if (board.getOrientation() !== requestedOrientation) await board.setOrientation(requestedOrientation);
    drawCoordinates();
    drawPlayers(session.state);
  });
}

function drawPlayers(state) {
  const playing = state.mode === "play";
  const bottom = board.getOrientation();
  const top = bottom === "w" ? "b" : "w";
  for (const [id, side] of [["top-player", top], ["bottom-player", bottom]]) {
    const row = $(id);
    const engine = playing && side !== state.player;
    row.querySelector(".player-name").textContent = playing ? (engine ? "Engine" : "You") : SIDES[side];
    row.querySelector(".player-side").textContent = playing ? ` (${SIDES[side]})` : "";
    if (engine && $("play").parentElement !== row) row.append($("play"));
  }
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
  $("bar").style.setProperty("--share", `${share * 100}%`);
  $("bar").setAttribute("aria-label", `Evaluation for White: ${score}`);
  const millions = (analysis?.nodes ?? 0) / 1e6;
  $("depth").textContent = analysis
    ? `Depth ${analysis.depth}, ${millions.toFixed(millions < 10 ? 1 : 0)} million positions${analysis.finished ? ", finished" : ""}`
    : "";
  // The first move is the one the arrow shows, so it has the same colour.
  const [, number = "", move = "", rest = ""] = /^(\S+\s)(\S+)(.*)$/.exec(analysis ? lineText(analysis.line.slice(0, 10)) : "") ?? [];
  const first = document.createElement("b");
  first.textContent = move;
  $("line").replaceChildren(number, first, rest);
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
    button.setAttribute("aria-label", `${move.number}. ${SIDES[move.color]}: ${move.san}`);
    if (i === ply - 1) {
      button.setAttribute("aria-current", "true");
      rows.get(move.number).classList.add("current-row");
    }
    button.onclick = () => session.goTo(i + 1);
    rows.get(move.number).append(button);
  });
  // The rows share one grid, so a missing last move needs its place too.
  if (moves.at(-1)?.color === "w") [...rows.values()].at(-1).append(document.createElement("span"));
  const list = $("moves");
  const hadFocus = list.contains(document.activeElement);
  list.replaceChildren(...rows.values());
  $("empty-moves").hidden = moves.length > 0;
  const current = list.querySelector("[aria-current]");
  // Scrolls the list only, and never the page.
  if (current) {
    const row = current.getBoundingClientRect();
    list.scrollTop += row.top + row.height / 2 - list.getBoundingClientRect().top - list.clientHeight / 2;
    if (hadFocus) current.focus({ preventScroll: true });
  } else {
    list.scrollTop = 0;
  }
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
  if (changed("player", "mode")) drawPlayers(state);

  $("status").textContent = statusText(state);
  $("status").classList.toggle("error", !!state.error || state.engine === "unsupported");
  $("play-tab").setAttribute("aria-pressed", playing);
  $("analyse-tab").setAttribute("aria-pressed", !playing);
  for (const id of ["play", "play-actions"]) $(id).hidden = !playing;
  for (const id of ["analysis", "import-panel", "bar"]) $(id).hidden = playing;
  $("level").value = state.level;
  $("toggle").textContent = state.analysing ? "Stop" : "Start";
  $("move-count").textContent = `${state.ply} / ${state.moves.length}`;
  $("move-count").setAttribute("aria-label", `Position ${state.ply} of ${state.moves.length}`);
  $("first").disabled = $("previous").disabled = state.ply === 0;
  $("next").disabled = $("last").disabled = state.ply === state.moves.length;
  $("take-back").disabled = !state.canTakeBack;
  $("resign").disabled = !state.canResign;
  shown = state;
}

// ---- Controls

// Older browsers that support the engine may not have native dialogs yet.
let dialogOpener;
function openDialog(dialog) {
  if (typeof dialog.showModal === "function") {
    dialog.showModal();
    return;
  }
  dialogOpener = document.activeElement;
  dialog.setAttribute("open", "");
  dialog.classList.add("fallback-dialog");
  document.body.classList.add("dialog-fallback-open");
  dialog.querySelector("select, input:checked").focus();
}

function closeDialog(dialog) {
  if (!dialog.classList.contains("fallback-dialog")) {
    dialog.close();
    return;
  }
  dialog.removeAttribute("open");
  dialog.classList.remove("fallback-dialog");
  document.body.classList.remove("dialog-fallback-open");
  dialogOpener?.focus();
}

LEVELS.forEach(({ name }, i) => {
  $("level").add(new Option(name, i));
});
/** One of the choices in the New game window: a radio button that shows only its label. */
function addChoice(group, name, value, text, ...pictures) {
  const label = document.createElement("label");
  const input = document.createElement("input");
  Object.assign(input, { type: "radio", name, value, className: "visually-hidden" });
  const caption = document.createElement("span");
  caption.textContent = text;
  label.append(input, ...pictures, caption);
  $(group).append(label);
}
/** A square of the board with the king of each given side. Two kings share the square, half each. */
function kingSquare(...sides) {
  const square = document.createElement("span");
  square.className = `king-square ${sides.join("")}`;
  for (const side of sides) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("viewBox", "4 4 32 32");
    svg.setAttribute("aria-hidden", "true");
    const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
    use.setAttribute("href", `${piecesUrl}#${side}k`);
    svg.append(use);
    square.append(svg);
  }
  return square;
}
addChoice("new-side", "side", "w", "White", kingSquare("w"));
addChoice("new-side", "side", "random", "Random", kingSquare("w", "b"));
addChoice("new-side", "side", "b", "Black", kingSquare("b"));
LEVELS.forEach(({ name }, i) => addChoice("new-level", "level", i, name));
const choices = $("new-game-form").elements;

$("level").onchange = () => session.setLevel(Number($("level").value));
$("new").onclick = () => {
  choices.side.value = session.state.player;
  choices.level.value = session.state.level;
  $("new-game-note").hidden = !session.state.moves.length;
  openDialog($("new-game-dialog"));
};
$("new-game-form").onsubmit = (event) => {
  event.preventDefault();
  session.newGame({ player: choices.side.value, level: Number(choices.level.value) });
  closeDialog($("new-game-dialog"));
  flipTo(session.state.player);
};
$("cancel-new").onclick = () => closeDialog($("new-game-dialog"));
$("take-back").onclick = () => session.takeBack();
$("resign").onclick = () => session.resign();
$("play-tab").onclick = () => session.setMode("play");
$("analyse-tab").onclick = () => session.setMode("analyse");
$("toggle").onclick = () => session.setAnalysing(!session.state.analysing);
$("first").onclick = () => session.goTo(0);
$("previous").onclick = () => session.goTo(session.state.ply - 1);
$("next").onclick = () => session.goTo(session.state.ply + 1);
$("last").onclick = () => session.goTo(session.state.moves.length);
$("flip").onclick = () => flipTo(requestedOrientation === "w" ? "b" : "w");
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
  const dialog = document.querySelector("dialog[open]");
  if (dialog) {
    if (dialog.classList.contains("fallback-dialog")) {
      if (event.key === "Escape") closeDialog(dialog);
      if (event.key === "Tab") {
        const controls = [...dialog.querySelectorAll("button, select, input:checked")];
        const first = controls[0];
        const last = controls.at(-1);
        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      }
    }
    return;
  }
  if (event.target.closest?.("input, textarea, select, svg")) return;
  if (event.altKey || event.ctrlKey || event.metaKey) return;
  if (event.key === "ArrowLeft") session.goTo(session.state.ply - 1);
  else if (event.key === "ArrowRight") session.goTo(session.state.ply + 1);
  else return;
  event.preventDefault();
});

// ---- Appearance
const systemTheme = matchMedia("(prefers-color-scheme: dark)");
let theme = "system";
try {
  const saved = localStorage.getItem("chess-engine-theme");
  if (["dark", "light", "system"].includes(saved)) theme = saved;
} catch {
  // The page can still use a theme when storage is unavailable.
}
function drawTheme() {
  document.documentElement.dataset.theme = theme === "system" ? (systemTheme.matches ? "dark" : "light") : theme;
  $("theme").value = theme;
}
systemTheme.addEventListener("change", drawTheme);
$("theme").onchange = () => {
  theme = $("theme").value;
  try { localStorage.setItem("chess-engine-theme", theme); } catch { /* Optional preference. */ }
  drawTheme();
};
$("settings").onclick = () => openDialog($("settings-dialog"));
$("settings-dialog").querySelector("form").onsubmit = (event) => {
  event.preventDefault();
  closeDialog($("settings-dialog"));
};

// ---- Start
drawTheme();
drawCoordinates();
draw(session.state);
session.subscribe(draw);
session.start();
