"""Rescores one file and checks that only the scores changed, and to the right values.

  python test_rescore.py TEACHER FILE
"""
import sys
import torch
from teacher import RESULT_SHARE, expected, load, load_file, rescore, rooms, targets

net, rec = load(sys.argv[1]).eval(), load_file(sys.argv[2])[:300_000]
new = rescore(net, torch.compile(net), rec)
assert (new[:, :24] == rec[:, :24]).all() and (new[:, 26:] == rec[:, 26:]).all()
few = torch.randperm(len(rec), device="cuda")[:4096]
with torch.no_grad(), torch.autocast("cuda", dtype=torch.bfloat16):
    s, r = expected(net(rec[few], rooms(net.tokens)[-1]))
want = ((1 - RESULT_SHARE) * s + RESULT_SHARE * r).clamp(1e-4, 1 - 1e-4)
off = (targets(new[few])[0] - want).abs()
assert off.max() < 0.03 and off.mean() < 0.003, (off.max(), off.mean())
old = targets(rec)[0]
print("rescoring passes: off by", f"{off.mean():.5f} on average, {off.max():.5f} at most; the scores moved by {(targets(new)[0] - old).abs().mean():.4f}")
