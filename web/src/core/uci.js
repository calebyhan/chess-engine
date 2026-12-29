// Reads the lines that the engine sends.

export function parseLine(line) {
  const [type, ...words] = line.split(" ");
  if (type === "bestmove") return { type, move: words[0] === "0000" ? null : words[0] };
  if (type === "bench") return { type, nodes: Number(words[0]), speed: Number(words[2]) };
  if (type !== "info") return { type: "error", text: words.join(" ") || line };
  const after = (name) => words[words.indexOf(name) + 1];
  const score = words.indexOf("score");
  return {
    type,
    depth: Number(after("depth")),
    nodes: Number(after("nodes")),
    speed: Number(after("nps")),
    /** For the side to move: `mate` in moves, or `cp` in hundredths of a pawn. */
    score: { [words[score + 1]]: Number(words[score + 2]) },
    line: words.slice(words.indexOf("pv") + 1),
  };
}

/** The same score as White sees it. */
export function forWhite(score, turn) {
  if (turn === "w") return score;
  const [[unit, value]] = Object.entries(score);
  return { [unit]: value === 0 ? 0 : -value };
}

export function formatScore({ mate, cp }) {
  if (mate !== undefined) return `${mate < 0 ? "−" : ""}#${Math.abs(mate)}`;
  const sign = cp > 0 ? "+" : cp < 0 ? "−" : "";
  return `${sign}${(Math.abs(cp) / 100).toFixed(2)}`;
}

/** White's share of the evaluation bar, from 0 to 1. */
export function whiteShare({ mate, cp }) {
  if (mate !== undefined) return mate > 0 ? 1 : 0;
  return 1 / (1 + Math.exp(-cp / 250));
}
