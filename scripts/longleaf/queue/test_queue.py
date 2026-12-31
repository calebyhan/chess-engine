"""Runs the queue against a pretend Slurm: python3 test_queue.py

The pretend shares write scores drawn at random for a known strength, so this
checks the queue and its arithmetic, not the engine.
"""
import importlib.util
import os
import random
import shutil
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(folder):
    shutil.copy(os.path.join(HERE, "queue.py"), folder)
    # Not by name: the standard library has a queue too.
    spec = importlib.util.spec_from_file_location("match_queue", os.path.join(folder, "queue.py"))
    q = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(q)
    os.makedirs(q.path("tests"))
    return q


class Slurm:
    """Every look at the queue plays a fifth of each running share."""

    def __init__(self, q, chances):
        self.q, self.chances = q, chances
        self.jobs, self.next, self.most, self.cancelled = {}, 1, 0, 0
        self.broken = False

    def call(self, *command, **options):
        return getattr(self, command[0])(command[1:], options)

    def squeue(self, args, options):
        for job, tasks in list(self.jobs.items()):
            for task in list(tasks):
                self.advance(job, task, tasks)
            if not tasks:
                del self.jobs[job]
        return "".join((job + "\n") * len(tasks) for job, tasks in self.jobs.items())

    def advance(self, job, task, tasks):
        share = tasks[task]
        if share["build"]:
            folder = self.q.path("builds", share["build"])
            self.q.write(folder + "/sha256.txt", share["build"] + " x\n")
            self.q.write(folder + "/bench.txt", "1\n")
        elif not self.broken:
            for _ in range(self.q.ROUNDS // 5):
                share["pairs"][random.choices(range(5), self.chances)[0]] += 1
            p = share["pairs"]
            wins, losses = p[3] + 2 * p[4], p[1] + 2 * p[0]
            games = 2 * sum(p)
            with open(share["log"], "a") as f:
                f.write("Games: %d, Wins: %d, Losses: %d, Draws: %d, Points: 0\nPtnml(0-2): %s, x\n"
                        % (games, wins, losses, games - wins - losses, p))
                if sum(p) >= self.q.ROUNDS:
                    f.write("finished\n")
        share["left"] -= 1
        if not share["left"]:
            del tasks[task]

    def sbatch(self, args, options):
        job, self.next = str(self.next), self.next + 1
        values = dict(a.lstrip("-").split("=", 1) for a in args if a.startswith("--") and "=" in a)
        if args[-1].endswith("build.sbatch"):
            commit = values["export"].split("COMMIT=")[1].split(",")[0]
            self.jobs[job] = {1: {"build": commit, "left": 1}}
        else:
            count = int(values["array"].split("-")[1])
            self.jobs[job] = {
                n: {"build": None, "left": 5, "pairs": [0] * 5,
                    "log": values["output"].replace("%A", job).replace("%a", str(n))}
                for n in range(1, count + 1)
            }
        shares = sum(len(t) for t in self.jobs.values() if not any(s["build"] for s in t.values()))
        self.most = max(self.most, shares)
        return job + "\n"

    def scancel(self, args, options):
        del self.jobs[args[0]]
        self.cancelled += 1
        return ""


EVEN = [0.02, 0.23, 0.5, 0.23, 0.02]
BETTER = [0.01, 0.19, 0.5, 0.27, 0.03]


class QueueTest(unittest.TestCase):
    def setUp(self):
        random.seed(5)
        self.folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.folder)

    def play(self, chances, names=("a",), mode="gain", broken=False, before=None):
        q = load(self.folder)
        slurm = Slurm(q, chances)
        slurm.broken = broken
        q.call = slurm.call
        for name in names:
            os.makedirs(q.path("tests", name))
            q.write(q.path("tests", name, "state.json"), q.json.dumps({
                "new": name, "base": "base", "mode": mode, "status": "QUEUED",
                "skip_tests": False, "seed": 1, "jobs": []}))
        if before:
            before(q)
        for _ in range(5000):
            if not q.tick():
                break
        self.assertEqual(slurm.jobs, {})
        self.assertLessEqual(slurm.most, q.MAX_SHARES)
        lines = [line.split("\t") for line in q.read(q.path("results.tsv")).splitlines()]
        self.assertEqual(len(lines), len(names))
        return q, slurm, {line[1]: line for line in lines}

    def test_accepts_a_better_version_and_stops_early(self):
        _, slurm, lines = self.play(BETTER)
        self.assertEqual(lines["a"][2], "ACCEPTED")
        self.assertLess(int(lines["a"][4]), 60000)
        self.assertGreater(slurm.cancelled, 0)

    def test_rejects_a_worse_version(self):
        _, _, lines = self.play(BETTER[::-1])
        self.assertEqual(lines["a"][2], "REJECTED")

    def test_equal_versions_rarely_pass(self):
        _, _, lines = self.play(EVEN, ["n%02d" % n for n in range(12)])
        passed = [n for n, line in lines.items() if line[2] == "ACCEPTED"]
        self.assertLessEqual(len(passed), 2)

    def test_never_plays_more_than_allowed(self):
        q, _, lines = self.play(BETTER, mode="large", before=lambda q: q.MODES.update(large=(-50.0, 50.0, 2000)) or setattr(q, "LIMIT", 1e9))
        self.assertEqual(lines["a"][2:5], ["UNDECIDED", "large", "2000"])

    def test_measuring_plays_every_game(self):
        _, _, lines = self.play(BETTER, mode="measure")
        self.assertEqual(lines["a"][2:5], ["MEASURED", "measure", "15000"])

    def test_slower_games_get_more_time(self):
        q = load(self.folder)
        self.assertEqual([q.minutes(c) for c in ("5+0.05", "20+0.2", "1")], [60, 240, 60])
        for bad in ("5+", "x", "5+0.05,A=1", "5 5"):
            self.assertRaises(q.argparse.ArgumentTypeError, q.time_control, bad)

    def test_shares_that_die_break_the_test(self):
        _, _, lines = self.play(EVEN, broken=True)
        self.assertEqual(lines["a"][2], "BROKEN")

    def test_a_stop_file_ends_it(self):
        _, _, lines = self.play(EVEN, before=lambda q: q.write(q.path("tests", "a", "stop"), ""))
        self.assertEqual(lines["a"][2], "STOPPED")

    def test_openings_do_not_repeat_between_shares(self):
        q = load(self.folder)
        slurm, seen = Slurm(q, EVEN), []

        def call(*command, **options):
            if command[0] == "sbatch" and command[-1].endswith("share.sbatch"):
                first = int(command[3].split("FIRST=")[1].split(",")[0])
                seen.extend(range(first, first + int(command[2].split("-")[-1])))
            return slurm.call(*command, **options)

        q.call = call
        os.makedirs(q.path("tests", "a"))
        q.write(q.path("tests", "a", "state.json"), q.json.dumps({
            "new": "a", "base": "b", "mode": "gain", "status": "QUEUED",
            "skip_tests": False, "seed": 1, "jobs": []}))
        while q.tick():
            pass
        self.assertEqual(seen, list(range(len(seen))))

    def test_score_agrees_with_known_match(self):
        # Checked against score.sh: 10, 200, 500, 260, 30 with bounds 0 and 10.
        q = load(self.folder)
        elo, error, llr = q.judge([10, 200, 500, 260, 30], 0, 10)
        self.assertAlmostEqual(elo, 17.4, 1)
        self.assertAlmostEqual(error, 8.4, 1)
        self.assertAlmostEqual(llr, 4.33, 2)


if __name__ == "__main__":
    unittest.main()
