"""The teacher: a large network that learns to predict the search score and the
result of self-play positions. It is far too slow to play with. Its predictions
become the scores from which the engine's small network learns.

It sees one token for each piece (or, to compare, one for each square), and is
told which piece attacks what. Everything is seen from the side to move, and
mirrored so that the own king stands on files a to d.

  python teacher.py train NAME --minutes 60 --data 'run-1/task-0[0-2]?' ...
  python teacher.py test NAME FILE ...
  python teacher.py rescore NAME --out FOLDER --data 'run-1/task-0[0-2]?' ...
"""
import argparse, glob, json, math, os, threading, time
from concurrent.futures import ThreadPoolExecutor
import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

RECORD = 32
SCALE = 400.0  # centipawns that count as 1 before the sigmoid, as in the trainer
RESULT_SHARE = 0.3  # of the trainer's target, only used to report the same error
BLOCK = 2048  # positions read from one place


def tables():
    """What each piece attacks on an empty board, and which squares lie between two."""
    reach = torch.zeros(13, 64, 64, dtype=torch.bool)
    between = torch.zeros(4096, 64)
    lines = [(1, 0), (-1, 0), (0, 1), (0, -1)]
    diagonals = [(1, 1), (1, -1), (-1, 1), (-1, -1)]
    knight = [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)]
    # Pawn, knight, bishop, rook, queen, king, first the own, then the opponent's.
    steps = {1: [(1, 1), (1, -1)], 7: [(-1, 1), (-1, -1)]}
    slides = {}
    for o in (0, 6):
        steps[2 + o], steps[6 + o] = knight, lines + diagonals
        slides[3 + o], slides[4 + o], slides[5 + o] = diagonals, lines, lines + diagonals
    for a in range(64):
        rank, file = divmod(a, 8)
        for piece, moves in steps.items():
            for dr, df in moves:
                if 0 <= rank + dr < 8 and 0 <= file + df < 8:
                    reach[piece, a, (rank + dr) * 8 + file + df] = True
        for dr, df in lines + diagonals:
            passed, r, f = [], rank + dr, file + df
            while 0 <= r < 8 and 0 <= f < 8:
                b = r * 8 + f
                between[a * 64 + b, passed] = 1
                for piece, moves in slides.items():
                    if (dr, df) in moves:
                        reach[piece, a, b] = True
                passed.append(b)
                r, f = r + dr, f + df
    return reach, between


class Board(nn.Module):
    """Turns 32-byte records into pieces on 64 squares and an attack table."""

    def __init__(self):
        super().__init__()
        reach, between = tables()
        self.register_buffer("reach", reach.view(13, -1), persistent=False)
        self.register_buffer("between", between.T.contiguous(), persistent=False)
        self.register_buffer("bits", torch.arange(8), persistent=False)
        mirrored = torch.stack([torch.arange(64), torch.arange(64) ^ 7])
        self.register_buffer("mirrored", mirrored, persistent=False)

    def forward(self, rec):
        occ = ((rec[:, :8, None] >> self.bits) & 1).flatten(1).long()
        packed = rec[:, 8:24]
        nibbles = torch.stack([packed & 15, packed >> 4], 2).flatten(1).long()
        nth = (occ.cumsum(1) - 1).clamp(min=0)
        kind = nibbles.gather(1, nth)
        board = occ * (1 + (kind & 7) + 6 * (kind >> 3))
        board = board.gather(1, self.mirrored[((rec[:, 27] & 7) > 3).long()])
        occ = (board > 0).float()
        clear = (occ @ self.between) < 0.5
        squares = torch.arange(64, device=rec.device)
        reach = self.reach.view(13, 64, 64)[board, squares].flatten(1)
        return board, (reach & clear).view(-1, 64, 64)


class Block(nn.Module):
    def __init__(self, dim, heads):
        super().__init__()
        self.heads = heads
        self.norm1, self.norm2 = nn.LayerNorm(dim), nn.LayerNorm(dim)
        self.qkv = nn.Linear(dim, 3 * dim, bias=False)
        self.out = nn.Linear(dim, dim, bias=False)
        self.up = nn.Linear(dim, 4 * dim, bias=False)
        self.down = nn.Linear(2 * dim, dim, bias=False)
        self.place = nn.Parameter(torch.zeros(65 * 65, heads))
        self.relation = nn.Parameter(torch.zeros(5, heads))

    def forward(self, x, pair, relation):
        b, n, d = x.shape
        q, k, v = self.qkv(self.norm1(x)).view(b, n, 3, self.heads, -1).permute(2, 0, 3, 1, 4)
        # Which squares the two stand on, and whether one attacks the other. The
        # last relation is "not there".
        away = torch.zeros_like(self.relation)
        away[4] = -1e4
        bias = (F.embedding(pair, self.place) + F.embedding(relation, self.relation + away)).permute(0, 3, 1, 2)
        y = F.scaled_dot_product_attention(q, k, v, attn_mask=bias.to(q.dtype))
        x = x + self.out(y.transpose(1, 2).reshape(b, n, d))
        a, g = self.up(self.norm2(x)).chunk(2, 2)
        return x + self.down(a * F.silu(g))


class Teacher(nn.Module):
    def __init__(self, tokens, dim, layers, heads):
        super().__init__()
        self.tokens = tokens
        self.board = Board()
        self.piece = nn.Embedding(13, dim)
        self.square = nn.Embedding(65, dim)
        self.attacks = nn.Linear(64, dim, bias=False)
        self.attacked = nn.Linear(13, dim, bias=False)
        self.blocks = nn.ModuleList(Block(dim, heads) for _ in range(layers))
        self.norm = nn.LayerNorm(dim)
        self.head = nn.Linear(dim, 4)
        for m in self.modules():
            if isinstance(m, (nn.Linear, nn.Embedding)):
                nn.init.normal_(m.weight, std=0.02)
        for block in self.blocks:
            for m in (block.out, block.down):
                nn.init.normal_(m.weight, std=0.02 / math.sqrt(2 * layers))
        nn.init.zeros_(self.head.weight)

    def forward(self, rec, room):
        """`room` is how many pieces fit, when each has a token."""
        with torch.no_grad(), torch.autocast("cuda", enabled=False):
            board, attack = self.board(rec)
            b = len(rec)
            # How many pieces of each kind attack each square.
            kinds = F.one_hot(board, 13).float()
            attackers = attack.float().transpose(1, 2) @ kinds
            rows = attack.float()
            if self.tokens == "pieces":
                there, at = torch.sort((board > 0).int(), dim=1, descending=True, stable=True)
                there, at = there[:, :room].bool(), at[:, :room]
                board = board.gather(1, at)
                n = room
                attack = attack.flatten(1).gather(1, (at[:, :, None] * 64 + at[:, None]).flatten(1)).view(b, n, n)
                rows = rows.gather(1, at[:, :, None].expand(-1, -1, 64))
                attackers = attackers.gather(1, at[:, :, None].expand(-1, -1, 13))
            else:
                n = 64
                at = torch.arange(64, device=rec.device).expand(b, -1)
                there = torch.ones_like(at, dtype=torch.bool)
            relation = attack.int() + 2 * attack.transpose(1, 2).int()
            relation = torch.where(there[:, None], relation, 4)
            # The last token stands for the whole position.
            relation = F.pad(relation, (0, 1, 0, 1))
            relation[:, n, :n] = torch.where(there, 0, 4)
            place = F.pad(at, (0, 1), value=64)
            pair = place[:, :, None] * 65 + place[:, None]
        x = self.piece(board) + self.attacks(rows) + self.attacked(attackers)
        x = F.pad(x, (0, 0, 0, 1)) + self.square(place)
        for block in self.blocks:
            x = block(x, pair, relation)
        return self.head(self.norm(x[:, n])).float()


def targets(rec):
    score = (rec[:, 24].int() | (rec[:, 25].int() << 8)).to(torch.int16).float()
    return torch.sigmoid(score / SCALE), rec[:, 26].long()


def expected(out):
    """The predicted score and the predicted result, both from 0 to 1."""
    chance = out[:, 1:].softmax(1)
    return torch.sigmoid(out[:, 0]), chance[:, 2] + chance[:, 1] / 2


def rooms(tokens):
    return (12, 20, 32) if tokens == "pieces" else (64,)


def pieces(rec):
    count = torch.zeros(len(rec), dtype=torch.int, device=rec.device)
    for byte in range(8):
        for bit in range(8):
            count += (rec[:, byte] >> bit) & 1
    return count


class Reader:
    """Reads random places of all files at once and hands them out as pools."""

    def __init__(self, files, positions):
        self.files = files
        sizes = np.array([os.path.getsize(f) // RECORD for f in files])
        assert all(os.path.getsize(f) % RECORD == 0 for f in files)
        self.ends = np.cumsum(sizes // BLOCK)
        self.total = int(sizes.sum())
        self.blocks = positions // BLOCK
        self.random = np.random.default_rng(int(time.time()))
        self.threads = ThreadPoolExecutor(16)
        self.fetch()

    def fetch(self):
        self.pool = torch.empty(self.blocks * BLOCK, RECORD, dtype=torch.uint8, pin_memory=True)
        raw = self.pool.numpy()
        chosen = np.sort(self.random.choice(self.ends[-1], self.blocks, replace=False))
        slots = self.random.permutation(self.blocks)

        def read(job):
            for slot, block in job:
                f = int(np.searchsorted(self.ends, block, side="right"))
                place = int(block - (self.ends[f - 1] if f else 0))
                part = np.fromfile(self.files[f], np.uint8, BLOCK * RECORD, offset=place * BLOCK * RECORD)
                raw[slot * BLOCK : (slot + 1) * BLOCK] = part.reshape(BLOCK, RECORD)

        jobs = list(zip(slots.tolist(), chosen.tolist()))
        self.work = [self.threads.submit(read, jobs[i::16]) for i in range(16)]

    def next(self):
        for w in self.work:
            w.result()
        pool = self.pool.cuda()
        self.fetch()
        return pool[torch.randperm(len(pool), device="cuda")]


@torch.no_grad()
def measure(net, rec, size=8192):
    """Errors of the score, of the trainer's whole target, and of the target's parts."""
    sums, count = torch.zeros(3, device="cuda", dtype=torch.double), 0
    held = pieces(rec)
    low = 0
    for room in rooms(net.tokens):
        part = rec[(held > low) & (held <= room)] if net.tokens == "pieces" else rec
        low = room
        for chunk in part.split(size):
            chunk = chunk.cuda()
            with torch.autocast("cuda", dtype=torch.bfloat16):
                out = net(chunk, room)
            score, result = targets(chunk)
            s, r = expected(out)
            whole = (1 - RESULT_SHARE) * score + RESULT_SHARE * result / 2
            mix = (1 - RESULT_SHARE) * s + RESULT_SHARE * r
            sums += torch.stack([((s - score) ** 2).sum(), ((mix - whole) ** 2).sum(), ((r - result / 2) ** 2).sum()])
            count += len(chunk)
    assert count == len(rec)
    return (sums / count).tolist()


def load_file(path, limit=None):
    data = np.fromfile(path, np.uint8).reshape(-1, RECORD)
    if limit:
        data = data[:: max(1, len(data) // limit)]
    return torch.from_numpy(data.copy()).cuda()


def report(net, files, limit=None):
    for path in files:
        a, b, c = measure(net, load_file(path, limit))
        print(f"  {path}: whole {b:.6f}, score {a:.6f}, result {c:.6f}", flush=True)


def train(o):
    files = sorted(f for p in o.data for d in glob.glob(p) for f in glob.glob(d + "/part-*.bin"))
    held = o.held
    files = [f for f in files if os.path.dirname(f) not in {os.path.dirname(h) for h in held}]
    torch.manual_seed(1)
    torch.set_float32_matmul_precision("high")
    shape = dict(tokens=o.tokens, dim=o.dim, layers=o.layers, heads=o.heads)
    net = Teacher(**shape).cuda()
    print(shape, sum(p.numel() for p in net.parameters()), "weights", flush=True)
    reader = Reader(files, o.pool)
    print(len(files), "files,", reader.total, "positions; held out:", *held, flush=True)
    decay = [p for n, p in net.named_parameters() if p.ndim > 1 and "place" not in n and "relation" not in n]
    others = [p for n, p in net.named_parameters() if not any(p is q for q in decay)]
    groups = [dict(params=decay, weight_decay=0.01), dict(params=others, weight_decay=0.0)]
    opt = torch.optim.AdamW(groups, lr=o.lr, betas=(0.9, 0.98), fused=True)
    run = torch.compile(net)
    begin = time.time()
    begin -= o.done * 60
    step = seen = 0
    lost = torch.zeros(2, device="cuda")
    shares = None
    said = time.time()
    while (time.time() - begin) / 60 < o.minutes:
        pool = reader.next()
        count = pieces(pool)
        groups, low = [], 0
        for room in rooms(o.tokens):
            groups.append(pool if o.tokens == "squares" else pool[(count > low) & (count <= room)])
            low = room
        if shares is None:  # The same in every step, so that shapes stay the same.
            shares = [max(8, round(o.batch * len(g) / len(pool) / 8) * 8) for g in groups]
            print("batch", dict(zip(rooms(o.tokens), shares)), flush=True)
        for i in range(min(len(g) // s for g, s in zip(groups, shares))):
            part = (time.time() - begin) / 60 / o.minutes
            if part >= 1:
                break
            rate = o.lr * min(1, (step + 1) / 1000) * max(0.01, 0.5 + 0.5 * math.cos(math.pi * part))
            for g in opt.param_groups:
                g["lr"] = rate
            for group, share, room in zip(groups, shares, rooms(o.tokens)):
                rec = group[i * share : (i + 1) * share]
                with torch.autocast("cuda", dtype=torch.bfloat16):
                    out = run(rec, room)
                score, result = targets(rec)
                error = ((torch.sigmoid(out[:, 0]) - score) ** 2).sum()
                doubt = F.cross_entropy(out[:, 1:], result, reduction="sum")
                ((error * 20 + doubt * 0.2) / sum(shares)).backward()
                lost += torch.stack([error, doubt]).detach()
            nn.utils.clip_grad_norm_(net.parameters(), 1.0)
            opt.step()
            opt.zero_grad(set_to_none=True)
            step, seen = step + 1, seen + sum(shares)
            if time.time() - said > 60:
                a, b = (lost / o.recent).tolist() if o.recent else (0, 0)
                rate_now = o.recent / (time.time() - said)
                print(f"{(time.time() - begin) / 60:.0f} min, {seen / 1e6:.0f} M, {rate_now:.0f}/s, score {a:.6f}, doubt {b:.4f}", flush=True)
                said, o.recent = time.time(), 0
                lost.zero_()
            o.recent += sum(shares)
        if time.time() - o.tested > 900:
            report(net, held, 100_000)
            torch.save(dict(shape=shape, net=net.state_dict()), f"{o.name}.part")
            o.tested = time.time()
    torch.save(dict(shape=shape, net=net.state_dict(), seen=seen), f"{o.name}.pt")
    print("whole held-out files:", flush=True)
    report(net, held)
    print("finished", flush=True)


def load(name):
    saved = torch.load(f"{name}.pt", map_location="cuda")
    net = Teacher(**saved["shape"]).cuda()
    net.load_state_dict(saved["net"])
    return net


@torch.no_grad()
def rescore(net, run, rec, size=8192):
    """The same positions with the teacher's opinion as their score.

    The score then already holds the expected result, so a network must learn
    from it alone, with a result share of 0."""
    answer = torch.empty(len(rec), device="cuda")
    held, low = pieces(rec), 0
    for room in rooms(net.tokens):
        chosen = torch.nonzero((held > low) & (held <= room) if net.tokens == "pieces" else held > 0)[:, 0]
        low = room
        for index in chosen.split(size):
            part = rec[index]
            if len(index) < size:  # Always the same shape, or it compiles again.
                part = part.repeat(size // len(index) + 1, 1)[:size]
            with torch.autocast("cuda", dtype=torch.bfloat16):
                s, r = expected(run(part, room))
            answer[index] = ((1 - RESULT_SHARE) * s + RESULT_SHARE * r)[: len(index)]
    score = (torch.logit(answer.double(), 1e-4) * SCALE).round().to(torch.int16)
    out = rec.clone()
    out[:, 24:26] = score[:, None].contiguous().view(torch.uint8).view(-1, 2)
    return out


def rescore_files(o):
    """Writes ../chess-data/run-1/task-001 to OUT/run-1/task-001, one of SHARES parts of the work."""
    net = load(o.name).eval()
    run = torch.compile(net)
    files = sorted(f for p in o.data for d in glob.glob(p) for f in glob.glob(d + "/part-*.bin"))[o.share :: o.shares]
    begin, seen = time.time(), 0
    for n, path in enumerate(files):
        target = os.path.join(o.out, *path.split("/")[-3:])
        size = os.path.getsize(path)
        if os.path.exists(target) and os.path.getsize(target) == size:
            continue
        os.makedirs(os.path.dirname(target), exist_ok=True)
        out = rescore(net, run, load_file(path)).cpu().numpy()
        assert out.nbytes == size
        out.tofile(target + ".new")
        os.replace(target + ".new", target)
        seen += len(out)
        if n % 50 == 0:
            print(f"{n + 1} of {len(files)} files, {seen / (time.time() - begin):.0f}/s", flush=True)
    print("finished", seen, flush=True)


if __name__ == "__main__":
    a = argparse.ArgumentParser()
    a.add_argument("what", choices=["train", "test", "rescore"])
    a.add_argument("name")
    a.add_argument("files", nargs="*")
    a.add_argument("--data", nargs="*", default=[])
    a.add_argument("--held", nargs="+", default=[])
    a.add_argument("--tokens", default="pieces")
    a.add_argument("--dim", type=int, default=256)
    a.add_argument("--layers", type=int, default=8)
    a.add_argument("--heads", type=int, default=8)
    a.add_argument("--batch", type=int, default=4096)
    a.add_argument("--lr", type=float, default=1e-3)
    a.add_argument("--minutes", type=float, default=60)
    a.add_argument("--pool", type=int, default=1 << 24)
    a.add_argument("--out")
    a.add_argument("--share", type=int, default=0)
    a.add_argument("--shares", type=int, default=1)
    o = a.parse_args()
    o.done, o.recent, o.tested = 0, 0, time.time()
    if o.what == "train":
        train(o)
    elif o.what == "rescore":
        rescore_files(o)
    else:
        report(load(o.name), o.files)
