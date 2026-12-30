#!/usr/bin/env python3
"""Tells what ending games early would have changed in games that were played out.

    python3 early_end.py ../../chess-match/*/games-*.pgn

Uses the rules of share.sbatch: a side 6 pawns up for 3 moves each, or after move 34 a
score within 0.2 for 8 moves each with no capture or pawn move in between.
"""
import re
import sys

RESULTS = {"1-0": 1, "0-1": -1, "1/2-1/2": 0}
MOVE = re.compile(r"([A-Za-z][\w+#=-]*)\s+\{([+-]?)(M?)([\d.]+)/\d+ ")


def early(moves, white_first):
    """After how many moves the game would have ended, and with what result."""
    ahead = level = 0
    for i, (move, sign, mate, value) in enumerate(moves):
        score = 99.0 if mate else float(value)
        if sign == "-":
            score = -score
        white = score if (i % 2 == 0) == white_first else -score
        if white >= 6:
            ahead = max(ahead, 0) + 1
        elif white <= -6:
            ahead = min(ahead, 0) - 1
        else:
            ahead = 0
        if "x" in move or move[0] in "abcdefgh":
            level = 0
        level = level + 1 if abs(score) <= 0.2 else 0
        if abs(ahead) >= 6:
            return i + 1, 1 if ahead > 0 else -1
        # The book has played 8 moves already.
        if i // 2 + 8 >= 34 and level >= 16:
            return i + 1, 0
    return len(moves), None


def main():
    games = ended = 0
    played = needed = 0
    changed = {}
    for name in sys.argv[1:]:
        with open(name, errors="replace") as f:
            text = f.read()
        for game in re.split(r"\n(?=\[Event )", text):
            result = re.search(r'\[Result "(.*?)"', game)
            if not result or result.group(1) not in RESULTS:
                continue
            true = RESULTS[result.group(1)]
            moves = MOVE.findall(game)
            stop, guess = early(moves, not re.search(r'\[FEN "\S+ b ', game))
            games += 1
            played += len(moves)
            needed += stop
            if guess is not None:
                ended += 1
                if guess != true:
                    kind = "draw to win" if guess else "win to draw"
                    if guess * true < 0:
                        kind = "loss to win"
                    changed[kind] = changed.get(kind, 0) + 1
    if not games or not played:
        sys.exit("No games.")
    print("%d games, %d would end early, %.1f%% fewer moves" % (games, ended, 100 * (1 - needed / played)))
    total = sum(changed.values())
    print("%d results change (%.2f%% of those): %s" % (total, 100 * total / max(ended, 1), changed or "none"))


if __name__ == "__main__":
    main()
