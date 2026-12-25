"""Plays one whole game through lichess-bot, without Lichess or a token.

    tools\\lichess-bot\\venv\\Scripts\\python.exe lichess\\test_game.py

It uses lichess-bot's own stand-in for the Lichess server and our config.yml. The
bot has Black. White is the same engine at one thread and little time.
"""
import multiprocessing
import os
import subprocess
import sys
import tempfile
import threading
import time
from datetime import timedelta

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(ROOT)
sys.path.insert(0, os.path.join(ROOT, "tools", "lichess-bot"))

import chess  # noqa: E402
import chess.engine  # noqa: E402
from lib import config, lichess_bot  # noqa: E402
from test_bot.lichess import Lichess  # noqa: E402

BASE, INCREMENT = 20.0, 0.5


def play(moves, boards, clocks, report):
    """Acts as the server and as White."""
    board = chess.Board()
    left = {chess.WHITE: BASE, chess.BLACK: BASE}
    slowest = 0.0

    def tell():
        boards.put(board)
        clocks.put((timedelta(seconds=left[True]), timedelta(seconds=left[False]), timedelta(seconds=INCREMENT)))

    white = chess.engine.SimpleEngine.popen_uci(os.path.join(ROOT, "builds", "lichess.exe"))
    while not board.is_game_over(claim_draw=True):
        if board.turn == chess.WHITE:
            board.push(white.play(board, chess.engine.Limit(time=0.02)).move)
            if not board.is_game_over(claim_draw=True):
                tell()
                sent = time.monotonic()
        else:
            while (move := moves.get()) is None:  # lichess-bot reconnected
                tell()
                moves.task_done()
            moves.task_done()
            spent = time.monotonic() - sent
            if board.fullmove_number == 1:
                spent = 0.0  # starting up. Lichess starts the clocks after this move
            slowest = max(slowest, spent)
            assert move in board.legal_moves, f"illegal move {move}"
            left[chess.BLACK] -= spent
            assert left[chess.BLACK] > 0, "lost on time"
            left[chess.BLACK] += INCREMENT
            board.push(move)
    white.quit()
    report.append((board.outcome(claim_draw=True), board.fullmove_number, left[chess.BLACK], slowest))


def stop(code, message):
    """Ends the helper processes of lichess-bot too, which would outlive this one."""
    sys.stdout.flush()
    for child in multiprocessing.active_children():
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(child.pid)], capture_output=True)
    print(message, flush=True)
    os._exit(code)


def main():
    settings = config.load_config(os.path.join("lichess", "config.yml"))
    settings.config["pgn_directory"] = tempfile.mkdtemp()
    lichess_bot.disable_restart()  # otherwise it stops at once
    manager = multiprocessing.Manager()
    moves, boards, clocks = manager.Queue(), manager.Queue(), manager.Queue()
    server = Lichess(moves, boards, clocks)
    report = []
    # Not joined at the end: the stand-in only knows how to end a game by mate.
    game = threading.Thread(target=play, args=(moves, boards, clocks, report), daemon=True)
    game.start()
    bot = threading.Thread(target=lichess_bot.start, daemon=True, args=(
        server, server.get_profile(), settings, 20, None, True), kwargs={"one_game": True})
    bot.start()
    game.join(timeout=300)
    if not report:
        stop(1, "FAILED: the game did not finish")
    outcome, length, left, slowest = report[0]
    stop(0, f"passed: {outcome.result()} by {outcome.termination.name.lower()}, {length} moves, "
            f"{left:.1f} s left, slowest move {slowest:.2f} s")


if __name__ == "__main__":
    main()
