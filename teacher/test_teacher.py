"""Checks the boards and attack tables against python-chess.

  python test_teacher.py FILE
"""
import sys
import chess
import numpy as np
import torch
from teacher import RECORD, Board, Teacher, pieces, targets

rec = np.fromfile(sys.argv[1], np.uint8).reshape(-1, RECORD)
rec = torch.from_numpy(rec[:: len(rec) // 2000][:2000].copy())
board, attack = Board()(rec)
score, _ = targets(rec)
raw = rec.numpy()
mirrored = 0
for n in range(len(rec)):
    real = chess.Board(None)
    occupied = int.from_bytes(raw[n, :8].tobytes(), "little")
    for i, sq in enumerate(chess.scan_forward(occupied)):
        code = raw[n, 8 + i // 2] >> (4 * (i % 2)) & 15
        real.set_piece_at(sq, chess.Piece(int(code & 7) + 1, not code & 8))
    if raw[n, 27] % 8 > 3:
        real = real.transform(chess.flip_horizontal)
        mirrored += 1
    assert chess.square_file(real.king(chess.WHITE)) < 4
    assert pieces(rec[n : n + 1]).item() == len(real.piece_map())
    for sq in range(64):
        p = real.piece_at(sq)
        want = 0 if p is None else p.piece_type + (0 if p.color else 6)
        assert board[n, sq].item() == want, (n, sq)
        assert set(torch.nonzero(attack[n, sq]).flatten().tolist()) == set(real.attacks(sq)), (n, sq, real.fen())
    s = int(np.frombuffer(raw[n, 24:26].tobytes(), np.int16)[0])
    assert abs(score[n].item() - 1 / (1 + np.exp(-s / 400))) < 1e-5
assert 0 < mirrored < len(rec)

# Room to spare must not change what the network says.
torch.manual_seed(1)
net = Teacher("pieces", 32, 2, 4)
for p in net.parameters():
    torch.nn.init.normal_(p, std=0.1)
few = rec[pieces(rec) <= 20]
with torch.no_grad():
    a, b = net(few, 20), net(few, 32)
assert torch.allclose(a, b, atol=1e-4), (a - b).abs().max()
assert a.std(0).min() > 1e-3
print("tests pass:", len(rec), "boards,", mirrored, "mirrored,", len(few), "with room to spare")
