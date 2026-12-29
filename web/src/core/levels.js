// Weaker levels score every move with a search of `nodes` positions, then choose one at
// random. `spread` says how freely, and a move more than `most` worse is never chosen,
// both in hundredths of a pawn. tests/levels.mjs lets the levels play each other.
export const LEVELS = [
  { name: "Beginner", nodes: 20, spread: 160, most: 700 },
  { name: "Casual", nodes: 60, spread: 80, most: 350 },
  { name: "Club", nodes: 200, spread: 40, most: 180 },
  { name: "Expert", nodes: 1000, spread: 15, most: 60 },
  { name: "Master", milliseconds: 100 },
  { name: "Full strength", milliseconds: 2000 },
];

/** How long analysis looks at one position. */
export const ANALYSIS = { milliseconds: 120_000 };
