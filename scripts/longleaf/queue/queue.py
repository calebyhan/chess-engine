#!/usr/bin/env python3
"""Plays matches between versions of the engine, one after another, on the cluster.

    python3 queue.py add NEW BASE [--mode gain|large|keep] [--name TEXT] [--skip-tests]
    python3 queue.py status
    python3 queue.py stop TEST
    python3 queue.py run          only from queue.sbatch, which `add` submits

NEW and BASE are commits in repo.git, which scripts/longleaf-queue.ps1 pushes there.

The controller is a small job of its own. It has both versions built, submits
shares of 250 games, adds them up while they are played, and cancels the rest once
the sequential probability ratio test is decided. Everything about a test is in
its folder under tests/, and results.tsv has one line for each finished one.

Works with Python 3.6, and needs nothing else.
"""
import argparse
import json
import math
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
# The account may use 1,000 CPUs at once. The rest is for this program and builds.
SHARE_CPUS = 16
MAX_SHARES = int(os.environ.get("QUEUE_SHARES", 60))
MAX_TESTS = int(os.environ.get("QUEUE_TESTS", 4))
ROUNDS = int(os.environ.get("QUEUE_ROUNDS", 125))
SECONDS = float(os.environ.get("QUEUE_SECONDS", 30))
# Without work for this long, the controller ends. `add` starts it again.
IDLE = float(os.environ.get("QUEUE_IDLE", 1800))
LIFETIME = 9.5 * 24 * 3600

# Normalised Elo under H0 and H1, and the most games before giving up. For this
# engine 10 normalised Elo are about 4.7 ordinary ones.
MODES = {
    "gain": (0.0, 5.0, 60000),
    "large": (0.0, 10.0, 20000),
    # For removing code: accepted if it costs less than 5.
    "keep": (-5.0, 0.0, 60000),
    # Never decides, but plays them all, to measure a gain or look for faults.
    "measure": (0.0, 5.0, 15000),
}
LIMIT = math.log(0.95 / 0.05)
UNIT = 800 / math.log(10)
TC = "5+0.05"
BOOK = "8moves_v3.pgn"
# Before this many pairs the spread is not known well enough to decide.
MIN_PAIRS = 200
BAD = re.compile(r"loses on time|illegal move|disconnect|stall|crash")


def path(*parts):
    return os.path.join(HERE, *parts)


def read(name):
    try:
        with open(name, errors="replace") as f:
            return f.read()
    except FileNotFoundError:
        return ""


def write(name, text):
    """In one step, so that nobody ever reads half a file."""
    with open(name + ".new", "w") as f:
        f.write(text)
    os.replace(name + ".new", name)


def call(*command, **options):
    done = subprocess.run(
        command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True, **options
    )
    if done.returncode:
        raise RuntimeError("%s: %s" % (command[0], done.stderr.strip()))
    return done.stdout


def running():
    """The array jobs and single jobs of ours that wait or run: {job: tasks}."""
    jobs = {}
    for line in call("squeue", "--me", "-h", "-r", "-o", "%F").split():
        jobs[line] = jobs.get(line, 0) + 1
    return jobs


def submit(*options, **settings):
    # The controller's own job must not colour the settings of the new one.
    env = {k: v for k, v in os.environ.items() if not k.startswith("SLURM_") or k == "SLURM_CONF"}
    output = call("sbatch", "--parsable", *options, env=env, **settings)
    return output.strip().split(";")[0]


def minutes(control):
    """How long a share may take: an hour at 5+0.05, where it needs about 10 minutes."""
    base, _, increment = control.partition("+")
    # A game has about 100 moves for each side.
    return max(60, math.ceil(60 * (float(base) + 100 * float(increment or 0)) / 10))


# --- Scores -----------------------------------------------------------------


def count(log):
    """Wins, losses, draws and pairs by points in the last score of a log."""
    games = re.findall(r"^Games: (\d+), Wins: (\d+), Losses: (\d+), Draws: (\d+)", log, re.M)
    pairs = re.findall(r"^Ptnml\(0-2\): \[(\d+), (\d+), (\d+), (\d+), (\d+)\]", log, re.M)
    if not games or not pairs:
        return [0] * 3, [0] * 5
    return [int(n) for n in games[-1][1:]], [int(n) for n in pairs[-1]]


def judge(pairs, elo0, elo1):
    """Elo, its 95% error and the log-likelihood ratio, as in ../score.sh."""
    total = sum(pairs)
    if not total:
        return 0.0, 0.0, 0.0
    mean = sum(n * i / 4 for i, n in enumerate(pairs)) / total
    spread = sum(n * (i / 4 - mean) ** 2 for i, n in enumerate(pairs)) / total
    if not spread or not 0 < mean < 1:
        return 0.0, 0.0, 0.0

    def elo(score):
        score = min(max(score, 1e-6), 1 - 1e-6)
        return -400 * math.log10(1 / score - 1)

    error = 1.96 * math.sqrt(spread / total)
    t = (mean - 0.5) / math.sqrt(2 * spread)
    t0, t1 = elo0 / UNIT, elo1 / UNIT
    llr = total * math.log((1 + 2 * (t - t0) ** 2) / (1 + 2 * (t - t1) ** 2)) / 2
    return elo(mean), (elo(mean + error) - elo(mean - error)) / 2, llr


def normalised(pairs):
    """Normalised Elo and its 95% error. It tells how many games a decision takes."""
    total = sum(pairs)
    mean = sum(n * i / 4 for i, n in enumerate(pairs)) / total
    spread = sum(n * (i / 4 - mean) ** 2 for i, n in enumerate(pairs)) / total
    return UNIT * (mean - 0.5) / math.sqrt(2 * spread), UNIT * 1.96 / math.sqrt(2 * total)


# --- One test ---------------------------------------------------------------


class Test:
    def __init__(self, name):
        self.name = name
        self.folder = path("tests", name)
        self.state = json.loads(read(os.path.join(self.folder, "state.json")))

    def save(self):
        write(os.path.join(self.folder, "state.json"), json.dumps(self.state, indent=1))

    def logs(self):
        for job in self.state["jobs"]:
            for task in range(1, job["shares"] + 1):
                yield job["id"], read(os.path.join(self.folder, "%s-%d.log" % (job["id"], task)))

    def score(self):
        results, pairs, bad, dead = [0] * 3, [0] * 5, 0, 0
        live = running_now or {}
        for job, log in self.logs():
            r, p = count(log)
            results = [a + b for a, b in zip(results, r)]
            pairs = [a + b for a, b in zip(pairs, p)]
            bad += len(BAD.findall(log))
            dead += job not in live and not re.search("^finished$", log, re.M)
        return results, pairs, bad, dead

    def line(self):
        s = self.state
        elo0, elo1, _ = MODES[s["mode"]]
        results, pairs, bad, _ = self.score()
        elo, error, llr = judge(pairs, elo0, elo1)
        return "%s\t%s\t%s\t%d\t%d / %d / %d\t%+.1f ± %.1f\t%.2f\t%d\t%s" % (
            self.name, s["status"], s["mode"], sum(results), results[0], results[1],
            results[2], elo, error, llr, bad, s.get("note", ""),
        )

    def finish(self, status, note=""):
        self.state["status"], self.state["note"] = status, note
        # Read the score before cancelling, so that both agree on the games.
        text = self.line()
        self.save()
        for job in self.state["jobs"]:
            if job["id"] in (running_now or {}):
                call("scancel", job["id"])
        with open(path("results.tsv"), "a") as f:
            f.write(time.strftime("%Y-%m-%d %H:%M") + "\t" + text + "\n")
        print(text, flush=True)

    # The steps from here on are taken again and again until the test is over.

    def build(self):
        """Sees that both programs exist. True once they do."""
        ready = True
        for side in ("new", "base"):
            commit = self.state[side]
            folder = path("builds", commit)
            if os.path.exists(os.path.join(folder, "failed")):
                self.finish("BROKEN", "%s: %s" % (side, read(os.path.join(folder, "failed")).strip()))
                return False
            if os.path.exists(os.path.join(folder, "bench.txt")):
                continue
            ready = False
            job = read(os.path.join(folder, "job")).strip()
            if job and job in running_now:
                continue
            if job:
                # Its files can take a moment to show up here.
                self.state["missed"] = self.state.get("missed", 0) + 1
                self.save()
                if self.state["missed"] < 4:
                    continue
                write(os.path.join(folder, "failed"), "the build job ended early, see build.log\n")
                continue
            os.makedirs(folder, exist_ok=True)
            check = "0" if side == "base" or self.state["skip_tests"] else "1"
            job = submit("--export=ALL,COMMIT=%s,CHECK=%s" % (commit, check), path("build.sbatch"), cwd=HERE)
            write(os.path.join(folder, "job"), job + "\n")
        if ready:
            same = [read(path("builds", self.state[s], "sha256.txt")).split()[:1] for s in ("new", "base")]
            if same[0] == same[1]:
                self.finish("BROKEN", "both programs are identical")
                return False
        return ready

    def step(self, shares):
        """Looks at the score, and keeps up to `shares` shares going."""
        elo0, elo1, most = MODES[self.state["mode"]]
        results, pairs, _, dead = self.score()
        _, _, llr = judge(pairs, elo0, elo1)
        if self.state["mode"] != "measure" and sum(pairs) >= MIN_PAIRS and abs(llr) >= LIMIT:
            return self.finish("ACCEPTED" if llr > 0 else "REJECTED")
        if dead > 3 and dead > 0.05 * sum(j["shares"] for j in self.state["jobs"]):
            return self.finish("BROKEN", "%d shares ended early, see their logs" % dead)
        going = sum(running_now.get(j["id"], 0) for j in self.state["jobs"])
        submitted = sum(j["shares"] for j in self.state["jobs"])
        left = most // (2 * ROUNDS) - submitted
        if left <= 0 and not going:
            if self.state["mode"] == "measure":
                return self.finish("MEASURED", "normalised %+.1f ± %.1f" % normalised(pairs))
            return self.finish("UNDECIDED")
        wanted = min(shares - going, left)
        # In groups, not one by one, to go easy on the scheduler.
        if wanted > 0 and (wanted >= min(8, left) or not going):
            # All shares shuffle the book alike, and each starts further on in it.
            control = self.state.get("tc", TC)
            settings = "ALL,FIRST=%d,ROUNDS=%d,NEW=%s,BASE=%s,SEED=%d,TC=%s,BOOK=%s" % (
                submitted, ROUNDS, self.state["new"], self.state["base"], self.state["seed"], control,
                self.state.get("book", BOOK),
            )
            job = submit(
                "--array=1-%d" % wanted, "--export=" + settings, "--time=%d" % minutes(control),
                "--output=%s/%%A-%%a.log" % self.folder, path("share.sbatch"), cwd=self.folder,
            )
            self.state["jobs"].append({"id": job, "shares": wanted})
            running_now[job] = wanted
        self.save()


running_now = {}


def tests(*statuses):
    names = sorted(n for n in os.listdir(path("tests")) if os.path.exists(path("tests", n, "state.json")))
    return [t for t in map(Test, names) if not statuses or t.state["status"] in statuses]


def tick():
    """One look at everything. Returns whether there is any work."""
    global running_now
    running_now = running()
    for t in tests("QUEUED", "READY", "PLAYING"):
        if os.path.exists(os.path.join(t.folder, "stop")):
            t.finish("STOPPED")
    active = tests("QUEUED", "READY", "PLAYING")
    # Later ones are built already while the first ones play.
    for t in active[: MAX_TESTS + 2]:
        if t.state["status"] == "QUEUED" and t.build():
            t.state["status"] = "READY"
            t.save()
    playing = tests("PLAYING", "READY")[:MAX_TESTS]
    for i, t in enumerate(playing):
        t.state["status"] = "PLAYING"
        # The first ones get what cannot be divided evenly.
        t.step(MAX_SHARES // len(playing) + (i < MAX_SHARES % len(playing)))
    write(path("status.txt"), status())
    return bool(tests("QUEUED", "READY", "PLAYING"))


def status():
    head = "test\tstatus\tmode\tgames\twins / losses / draws\tElo\tLLR\tfailed\tnote"
    open_tests = [t.line() for t in tests("QUEUED", "READY", "PLAYING")]
    done = read(path("results.tsv")).splitlines()[-15:]
    return "\n".join(
        ["As of " + time.strftime("%Y-%m-%d %H:%M"), head] + (open_tests or ["nothing queued"])
        + ["", "Finished, newest last:"] + done
    ) + "\n"


def run():
    start = last = time.time()
    print("controller on", os.uname().nodename, flush=True)
    while time.time() - start < LIFETIME:
        try:
            if tick():
                last = time.time()
        except (RuntimeError, OSError, ValueError) as error:
            # Slurm or the storage may be away for a moment. Look again later.
            print(time.strftime("%H:%M:%S"), error, flush=True)
            last = time.time()
        if time.time() - last > IDLE:
            print("nothing to do")
            return
        time.sleep(SECONDS)
    start_controller()


def start_controller():
    """A second one waits until the first has ended, see queue.sbatch."""
    submit(path("queue.sbatch"), cwd=HERE)


def add(args):
    if not re.match(r"^[\w.-]+\.(pgn|epd)$", args.book) or not os.path.exists(path("tools", args.book)):
        sys.exit("No such book in tools: " + args.book)
    commits = []
    for revision in (args.new, args.base):
        commits.append(call("git", "--git-dir", path("repo.git"), "rev-parse", "--short=10", "--verify", revision + "^{commit}").strip())
    if commits[0] == commits[1]:
        sys.exit("Both versions are the same.")
    label = re.sub(r"[^A-Za-z0-9.-]+", "-", args.name or commits[0]).strip("-")
    name = "%s-%s" % (time.strftime("%Y%m%d-%H%M%S"), label)
    os.makedirs(path("tests", name))
    write(path("tests", name, "state.json"), json.dumps({
        "new": commits[0], "base": commits[1], "mode": args.mode, "status": "QUEUED",
        "skip_tests": args.skip_tests, "tc": args.tc, "book": args.book, "seed": int(time.time()) % 1000000, "jobs": [],
    }, indent=1))
    if "chess-queue" not in call("squeue", "--me", "-h", "-o", "%j").split():
        start_controller()
    print("test: " + name)


def time_control(text):
    if not re.match(r"^\d+(\.\d+)?(\+\d+(\.\d+)?)?$", text):
        raise argparse.ArgumentTypeError("not a time control: " + text)
    return text


def main():
    parser = argparse.ArgumentParser(description="Plays matches on the cluster, one after another.")
    commands = parser.add_subparsers(dest="command")
    a = commands.add_parser("add")
    a.add_argument("new")
    a.add_argument("base")
    a.add_argument("--mode", choices=sorted(MODES), default="gain")
    a.add_argument("--tc", type=time_control, default=TC, help="seconds, or seconds+increment")
    a.add_argument("--book", default=BOOK, help="a .pgn or .epd file in tools")
    a.add_argument("--name")
    a.add_argument("--skip-tests", action="store_true")
    commands.add_parser("status")
    s = commands.add_parser("stop")
    s.add_argument("test")
    commands.add_parser("run")
    args = parser.parse_args()
    os.makedirs(path("tests"), exist_ok=True)
    if args.command == "add":
        add(args)
    elif args.command == "status":
        print(status(), end="")
    elif args.command == "stop":
        if not os.path.exists(path("tests", args.test, "state.json")):
            sys.exit("No such test.")
        write(path("tests", args.test, "stop"), "")
    elif args.command == "run":
        run()
    else:
        parser.print_help()


if __name__ == "__main__":
    main()
